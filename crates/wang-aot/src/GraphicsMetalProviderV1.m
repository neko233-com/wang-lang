/* Separate compiler-owned fixed WGGB/WGGF Metal provider, private.
 * No window, arbitrary shader, raw Wang FFI or old GUI provider changes. */
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#include <dispatch/dispatch.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "GraphicsPacketV1.h"
#include "GraphicsMetalProviderV1.h"

#define WG3_SESSIONS 4
#define WG3_WAIT_NS (5LL*NSEC_PER_SEC)
#define WG3_MAX_READ ((size_t)WG3_MAX_PIXELS*4u)

@interface WG3Mesh : NSObject
@property uint64_t handle;
@property Wg3GeometryInfo info;
@property(strong) id<MTLBuffer> base,delta,index;
@end
@implementation WG3Mesh
@end

@interface WG3Pending : NSObject
@property(strong) id<MTLCommandBuffer> command;
@property(strong) id<MTLTexture> target;
@property(strong) id<MTLBuffer> palettes,readback;
@property(strong) NSArray<WG3Mesh *> *meshes;
@end
@implementation WG3Pending
@end

@interface WG3Session : NSObject
@property uint64_t handle, owner, sequence, uploads;
@property uint32_t width,height,pitch;
@property BOOL poisoned;
@property(strong) id<MTLDevice> device;
@property(strong) id<MTLCommandQueue> queue;
@property(strong) id<MTLRenderPipelineState> pipeline;
@property(strong) NSMutableArray *resources;
@property(strong) WG3Pending *pending;
@property(strong) NSData *frame;
@end
@implementation WG3Session
@end

/* Global registry and identities only. The owner thread serializes each
 * session, and the global mutex is never held during Metal/fence calls. */
static WG3Session *sessions[WG3_SESSIONS];
static bool reserved[WG3_SESSIONS],orphaned[WG3_SESSIONS];
static uint64_t slotOwner[WG3_SESSIONS];
static pthread_mutex_t registry=PTHREAD_MUTEX_INITIALIZER;
static uint32_t nonce,sessionSerial;
static uint64_t resourceSerial,ownerSerial;
static pthread_key_t ownerKey;
static pthread_once_t ownerOnce=PTHREAD_ONCE_INIT;
static int ownerKeyStatus=-1;
static void owner_exit(void *raw) {
    if(!raw)return;
    const uint64_t owner=*(const uint64_t *)raw;
    /* Only fixed native bookkeeping, no Objective-C/driver work or wait. */
    pthread_mutex_lock(&registry);
    for(unsigned i=0;i<WG3_SESSIONS;++i)if(slotOwner[i]==owner)orphaned[i]=true;
    pthread_mutex_unlock(&registry);
    free(raw);
}
static void owner_key_init(void){ownerKeyStatus=pthread_key_create(&ownerKey,owner_exit);}
static uint64_t owner_locked(bool create) {
    if(pthread_once(&ownerOnce,owner_key_init)!=0||ownerKeyStatus!=0)return 0;
    uint64_t *token=pthread_getspecific(ownerKey);
    if(token)return *token;
    if(!create||ownerSerial==UINT64_MAX)return 0;
    token=malloc(sizeof(*token));if(!token)return 0;
    *token=++ownerSerial;
    if(pthread_setspecific(ownerKey,token)!=0){free(token);return 0;}
    return *token;
}
static WG3Session *lookup(int64_t handle,int32_t *status) {
    *status=WG3_STALE;if(handle<=0)return nil;
    WG3Session *found=nil;
    pthread_mutex_lock(&registry);
    for(unsigned i=0;i<WG3_SESSIONS;++i){
        WG3Session *s=sessions[i];
        if(s&&s.handle==(uint64_t)handle){
            uint64_t owner=owner_locked(false);
            if(orphaned[i])*status=WG3_STALE;
            else if(!owner||s.owner!=owner)*status=WG3_OWNER;
            else {found=s;*status=WG3_OK;}
            break;
        }
    }
    pthread_mutex_unlock(&registry);
    return found;
}
static bool terminal(id<MTLCommandBuffer> command);
/* The exact owner token has retired, so its sessions cannot be accessed again.
 * Take a strong snapshot, check terminal state outside the registry, then
 * remove only the exact still-orphaned slot. An abandoned reservation is
 * not a published session and is deliberately not guessed safe to reclaim. */
static void reap_orphans(void) {
    @autoreleasepool {
        for(unsigned i=0;i<WG3_SESSIONS;++i){
            __attribute__((objc_precise_lifetime)) WG3Session *candidate=nil;
            pthread_mutex_lock(&registry);
            if(orphaned[i]&&!reserved[i])candidate=sessions[i];
            pthread_mutex_unlock(&registry);
            if(!candidate)continue;
            bool ready=false;
            @try{ready=!candidate.pending||terminal(candidate.pending.command);}
            @catch(NSException *e){(void)e;}
            if(!ready)continue;
            pthread_mutex_lock(&registry);
            if(orphaned[i]&&!reserved[i]&&sessions[i]==candidate){
                sessions[i]=nil;slotOwner[i]=0;orphaned[i]=false;
            }
            pthread_mutex_unlock(&registry);
            /* candidate stays strongly held until after unlock. */
        }
    }
}
static int reserve_session(int *slot,uint64_t *owner,uint64_t *handle) {
    *slot=-1;*owner=0;*handle=0;
    pthread_mutex_lock(&registry);
    for(unsigned i=0;i<WG3_SESSIONS;++i)if(!sessions[i]&&!reserved[i]){*slot=(int)i;break;}
    const uint64_t id=(*slot>=0&&sessionSerial<UINT32_MAX)?owner_locked(true):0;
    if(*slot>=0&&id&&sessionSerial<UINT32_MAX){
        if(!nonce){arc4random_buf(&nonce,sizeof(nonce));nonce&=0x7fffffffU;if(!nonce)nonce=1;}
        reserved[*slot]=true;orphaned[*slot]=false;slotOwner[*slot]=id;
        *owner=id;*handle=((uint64_t)nonce<<32)|++sessionSerial;
    }
    pthread_mutex_unlock(&registry);
    return *handle!=0;
}
static void publish_session(int slot,WG3Session *s) {
    pthread_mutex_lock(&registry);
    sessions[slot]=s;reserved[slot]=false;
    if(!s){slotOwner[slot]=0;orphaned[slot]=false;}
    pthread_mutex_unlock(&registry);
}
static uint64_t new_resource(int slot) {
    uint64_t word=0;
    pthread_mutex_lock(&registry);
    if(resourceSerial<(uint64_t)WG3_MAX_GENERATION)word=(++resourceSerial)*16u+(uint32_t)slot+1u;
    pthread_mutex_unlock(&registry);
    return word;
}
static WG3Mesh *mesh_at(WG3Session *s,uint64_t word) {
    if(word<17||word>(uint64_t)WG3_MAX_GENERATION*16u+WG3_RESOURCE_SLOTS||
       word%16u<1||word%16u>WG3_RESOURCE_SLOTS)return nil;
    id value=s.resources[(NSUInteger)(word%16u-1u)];
    if(value==[NSNull null])return nil;
    WG3Mesh *mesh=(WG3Mesh *)value;
    return mesh.handle==word?mesh:nil;
}
static bool dimensions(int32_t w,int32_t h) {
    return w>=1&&w<=2048&&h>=1&&h<=2048&&(uint64_t)w*(uint64_t)h<=WG3_MAX_PIXELS;
}
static id<MTLRenderPipelineState> fixed_pipeline(id<MTLDevice> device) {
    NSString *source=@"#include <metal_stdlib>\nusing namespace metal;\n"
    "struct VOut { float4 position [[position]]; };\n"
    "vertex VOut wg3_v(uint id [[vertex_id]],const device float* b [[buffer(0)]],"
    "const device float* d [[buffer(1)]],const device float* p [[buffer(2)]],constant float4& args [[buffer(3)]]) {"
    "uint at=id*20,dt=id*3;"
    "float3 local=float3(b[at],b[at+1],b[at+2])+args.z*float3(d[dt],d[dt+1],d[dt+2]);"
    "float4 pos=float4(local,1.0f);float3 skinned=float3(0);"
    "for(uint lane=0;lane<4;++lane){uint j=uint(b[at+10+lane])*12;float w=b[at+14+lane];"
    "float4 r0=float4(p[j],p[j+1],p[j+2],p[j+3]);"
    "float4 r1=float4(p[j+4],p[j+5],p[j+6],p[j+7]);"
    "float4 r2=float4(p[j+8],p[j+9],p[j+10],p[j+11]);"
    "skinned+=w*float3(dot(r0,pos),dot(r1,pos),dot(r2,pos));}"
    "VOut o;o.position=float4(2.0f*skinned.x/args.x-1.0f,1.0f-2.0f*skinned.y/args.y,0,1);return o;}\n"
    "fragment float4 wg3_f(constant float4& rgba [[buffer(0)]]){return rgba;}\n";
    NSError *error=nil;MTLCompileOptions *options=[MTLCompileOptions new];
    if(!options)return nil;
    if(@available(macOS 15.0,*)){options.mathMode=MTLMathModeSafe;options.mathFloatingPointFunctions=MTLMathFloatingPointFunctionsPrecise;}
    else return nil;
    id<MTLLibrary> library=[device newLibraryWithSource:source options:options error:&error];
    if(!library)return nil;
    MTLRenderPipelineDescriptor *desc=[MTLRenderPipelineDescriptor new];if(!desc)return nil;
    desc.vertexFunction=[library newFunctionWithName:@"wg3_v"];
    desc.fragmentFunction=[library newFunctionWithName:@"wg3_f"];
    if(!desc.vertexFunction||!desc.fragmentFunction)return nil;
    desc.colorAttachments[0].pixelFormat=MTLPixelFormatRGBA8Unorm;
    desc.colorAttachments[0].blendingEnabled=NO;
    return [device newRenderPipelineStateWithDescriptor:desc error:&error];
}
int32_t wg_graphics_open(int32_t width,int32_t height,int32_t backend,int32_t profile,int64_t *out) {
    if(!out)return WG3_INVALID;*out=0;
    if(backend!=WG3_BACKEND_METAL||profile!=WG3_PROFILE_FIXED_POSITION)return WG3_UNSUPPORTED;
    if(@available(macOS 15.0,*)){}else return WG3_UNSUPPORTED;
    if(!dimensions(width,height))return WG3_LIMIT;
    reap_orphans();
    int slot=-1;uint64_t owner=0,handle=0;
    if(!reserve_session(&slot,&owner,&handle))return WG3_LIMIT;
    int32_t status=WG3_DEVICE;
    @autoreleasepool {
        WG3Session *candidate=nil;
        @try {
            id<MTLDevice> device=MTLCreateSystemDefaultDevice();
            if(device){
                id<MTLCommandQueue> queue=[device newCommandQueue];
                id<MTLRenderPipelineState> pipeline=fixed_pipeline(device);
                if(queue&&pipeline){
                    candidate=[WG3Session new];
                    candidate.device=device;candidate.queue=queue;candidate.pipeline=pipeline;
                    candidate.width=(uint32_t)width;candidate.height=(uint32_t)height;
                    candidate.owner=owner;candidate.handle=handle;
                    candidate.resources=[NSMutableArray arrayWithCapacity:WG3_RESOURCE_SLOTS];
                    for(unsigned i=0;i<WG3_RESOURCE_SLOTS;++i)[candidate.resources addObject:[NSNull null]];
                    if(candidate.resources.count==WG3_RESOURCE_SLOTS)status=WG3_OK;
                }
            }else status=WG3_UNSUPPORTED;
        } @catch(NSException *e){(void)e;status=WG3_DEVICE;}
        @finally {
            publish_session(slot,status==WG3_OK?candidate:nil);
            if(status==WG3_OK)*out=(int64_t)handle;
        }
    }
    return status;
}
int32_t wg_graphics_upload(int64_t session,const uint8_t *packet,size_t length,int64_t *out) {
    if(!out)return WG3_INVALID;*out=0;
    if(!packet||length<32||length>WG3_MAX_GEOMETRY)return WG3_INVALID;
    int32_t status=WG3_DEVICE;
    @autoreleasepool {
        WG3Session *s=lookup(session,&status);
        if(!s)return status;
        if(s.poisoned||s.pending)return WG3_DEVICE;
        int slot=-1;
        for(unsigned i=0;i<WG3_RESOURCE_SLOTS;++i)if(s.resources[i]==[NSNull null]){slot=(int)i;break;}
        if(slot<0)return WG3_LIMIT;
        uint8_t *held=malloc(length);if(!held)return WG3_LIMIT;
        @try {
            memcpy(held,packet,length);
            Wg3GeometryInfo info;
            if(wg3_parse_geometry(held,length,&info)!=WG3_PARSE_OK)status=WG3_INVALID;
            else{
                const uint64_t handle=new_resource(slot);
                if(!handle)status=WG3_LIMIT;
                else{
                    id<MTLBuffer> b=[s.device newBufferWithBytes:held+info.base_offset length:(NSUInteger)info.vertices*80 options:MTLResourceStorageModeShared];
                    id<MTLBuffer> d=[s.device newBufferWithBytes:held+info.delta_offset length:(NSUInteger)info.vertices*12 options:MTLResourceStorageModeShared];
                    id<MTLBuffer> i=[s.device newBufferWithBytes:held+info.index_offset length:(NSUInteger)info.indices*4 options:MTLResourceStorageModeShared];
                    if(!b||!d||!i)status=WG3_LIMIT;
                    else{
                        WG3Mesh *mesh=[WG3Mesh new];
                        if(!mesh)status=WG3_LIMIT;
                        else{mesh.handle=handle;mesh.info=info;mesh.base=b;mesh.delta=d;mesh.index=i;
                            s.resources[(NSUInteger)slot]=mesh;++s.uploads;*out=(int64_t)handle;status=WG3_OK;}
                    }
                }
            }
        } @catch(NSException *e){(void)e;status=WG3_DEVICE;}
        @finally{free(held);}
    }
    return status;
}
static bool terminal(id<MTLCommandBuffer> command) {
    const MTLCommandBufferStatus status=command.status;
    return status==MTLCommandBufferStatusCompleted||status==MTLCommandBufferStatusError;
}
static int32_t render(WG3Session *s,const uint8_t *held,const Wg3FrameInfo *frame,NSArray<WG3Mesh *> *meshes) {
    size_t palette_offsets[WG3_MAX_DRAWS],palette_bytes=0;
    for(uint32_t i=0;i<frame->draws;++i){
        size_t n=frame->draw[i].palette_bytes;
        const size_t rounded=(n+255u)&~(size_t)255u;
        if(rounded>WG3_MAX_FRAME-palette_bytes)return WG3_LIMIT;
        palette_offsets[i]=palette_bytes;palette_bytes+=rounded;
    }
    id<MTLBuffer> palettes=[s.device newBufferWithLength:palette_bytes options:MTLResourceStorageModeShared];
    if(!palettes||!palettes.contents)return WG3_LIMIT;
    for(uint32_t i=0;i<frame->draws;++i){
        const Wg3DrawInfo *d=&frame->draw[i];
        memcpy((uint8_t *)palettes.contents+palette_offsets[i],held+d->palette_offset,d->palette_bytes);
    }
    MTLTextureDescriptor *tex=[MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm width:s.width height:s.height mipmapped:NO];
    if(!tex)return WG3_LIMIT;
    tex.storageMode=MTLStorageModePrivate;tex.usage=MTLTextureUsageRenderTarget;
    id<MTLTexture> target=[s.device newTextureWithDescriptor:tex];
    if(!target||[target isFramebufferOnly])return WG3_DEVICE;
    const size_t active=(size_t)s.width*4u,pitch=(active+255u)&~(size_t)255u;
    const size_t packed_size=active*s.height,read_size=pitch*s.height;
    if(packed_size>WG3_MAX_READ||read_size>WG3_MAX_READ+255u*2048u)return WG3_LIMIT;
    id<MTLBuffer> readback=[s.device newBufferWithLength:read_size options:MTLResourceStorageModeShared];
    if(!readback||!readback.contents)return WG3_LIMIT;
    id<MTLCommandBuffer> command=[s.queue commandBuffer];if(!command)return WG3_DEVICE;
    MTLRenderPassDescriptor *pass=[MTLRenderPassDescriptor renderPassDescriptor];if(!pass)return WG3_LIMIT;
    pass.colorAttachments[0].texture=target;
    pass.colorAttachments[0].loadAction=MTLLoadActionClear;
    pass.colorAttachments[0].storeAction=MTLStoreActionStore;
    const uint32_t c=frame->clear_rgba;
    pass.colorAttachments[0].clearColor=MTLClearColorMake((c&255u)/255.0,((c>>8)&255u)/255.0,((c>>16)&255u)/255.0,1.0);
    id<MTLRenderCommandEncoder> enc=[command renderCommandEncoderWithDescriptor:pass];
    if(!enc)return WG3_DEVICE;
    [enc setRenderPipelineState:s.pipeline];[enc setCullMode:MTLCullModeNone];
    [enc setViewport:(MTLViewport){0,0,s.width,s.height,0,1}];
    for(uint32_t j=0;j<frame->draws;++j){
        WG3Mesh *mesh=meshes[j];const Wg3DrawInfo *d=&frame->draw[j];
        float weight;memcpy(&weight,&d->weight_bits,sizeof(weight));
        float args[4]={(float)s.width,(float)s.height,weight,0};
        const uint32_t rgba=d->rgba;
        float color[4]={(rgba&255u)/255.0f,((rgba>>8)&255u)/255.0f,((rgba>>16)&255u)/255.0f,1.0f};
        [enc setVertexBuffer:mesh.base offset:0 atIndex:0];
        [enc setVertexBuffer:mesh.delta offset:0 atIndex:1];
        [enc setVertexBuffer:palettes offset:palette_offsets[j] atIndex:2];
        [enc setVertexBytes:args length:sizeof(args) atIndex:3];
        [enc setFragmentBytes:color length:sizeof(color) atIndex:0];
        Wg3GeometryInfo info=mesh.info;
        [enc drawIndexedPrimitives:MTLPrimitiveTypeTriangle indexCount:info.indices indexType:MTLIndexTypeUInt32 indexBuffer:mesh.index indexBufferOffset:0];
    }
    [enc endEncoding];
    id<MTLBlitCommandEncoder> blit=[command blitCommandEncoder];if(!blit)return WG3_DEVICE;
    [blit copyFromTexture:target sourceSlice:0 sourceLevel:0 sourceOrigin:MTLOriginMake(0,0,0)
        sourceSize:MTLSizeMake(s.width,s.height,1) toBuffer:readback destinationOffset:0
        destinationBytesPerRow:pitch destinationBytesPerImage:0];
    [blit endEncoding];
    dispatch_semaphore_t signal=dispatch_semaphore_create(0);if(!signal)return WG3_LIMIT;
    WG3Pending *pending=[WG3Pending new];if(!pending)return WG3_LIMIT;
    pending.command=command;pending.target=target;pending.palettes=palettes;pending.readback=readback;pending.meshes=meshes;
    [command addCompletedHandler:^(id<MTLCommandBuffer> completed){(void)completed;dispatch_semaphore_signal(signal);}];
    // Retain the entire submitted graph before commit. A timeout or
    // uncertain exception never releases resources while commands may run.
    s.pending=pending;
    [command commit];
    if(dispatch_semaphore_wait(signal,dispatch_time(DISPATCH_TIME_NOW,WG3_WAIT_NS))!=0){s.poisoned=YES;return WG3_TIMEOUT;}
    if(command.status!=MTLCommandBufferStatusCompleted||command.error){
        s.poisoned=YES;if(terminal(command))s.pending=nil;return WG3_DEVICE;
    }
    NSMutableData *packed=[NSMutableData dataWithLength:packed_size];
    if(!packed||!packed.mutableBytes){s.poisoned=YES;s.pending=nil;return WG3_LIMIT;}
    for(uint32_t y=0;y<s.height;++y)memcpy((uint8_t *)packed.mutableBytes+active*y,(const uint8_t *)readback.contents+pitch*y,active);
    NSData *finished=[packed copy];if(!finished){s.poisoned=YES;s.pending=nil;return WG3_LIMIT;}
    s.frame=finished;s.pitch=(uint32_t)pitch;s.sequence=frame->sequence;s.pending=nil;
    return WG3_OK;
}
int32_t wg_graphics_submit(int64_t session,const uint8_t *packet,size_t length) {
    if(!packet||length<48||length>WG3_MAX_FRAME)return WG3_INVALID;
    int32_t status=WG3_DEVICE;
    @autoreleasepool {
        WG3Session *s=lookup(session,&status);if(!s)return status;
        if(s.poisoned||s.pending)return WG3_DEVICE;
        uint8_t *held=malloc(length);if(!held)return WG3_LIMIT;
        @try {
            memcpy(held,packet,length);Wg3FrameInfo frame;
            if(wg3_parse_frame(held,length,&frame)!=WG3_PARSE_OK)status=WG3_INVALID;
            else if(frame.owner!=s.handle)status=WG3_OWNER;
            else if(frame.width!=s.width||frame.height!=s.height)status=WG3_INVALID;
            else if(s.sequence==INT64_MAX||frame.sequence!=s.sequence+1)status=WG3_STALE;
            else{
                NSMutableArray<WG3Mesh *> *meshes=[NSMutableArray arrayWithCapacity:frame.draws];
                status=meshes?WG3_OK:WG3_LIMIT;
                for(uint32_t i=0;status==WG3_OK&&i<frame.draws;++i){
                    WG3Mesh *mesh=mesh_at(s,frame.draw[i].handle);
                    if(!mesh){status=WG3_STALE;break;}
                    Wg3GeometryInfo info=mesh.info;
                    if(info.joints!=frame.draw[i].joints){status=WG3_INVALID;break;}
                    [meshes addObject:mesh];
                }
                if(status==WG3_OK){NSArray<WG3Mesh *> *ready=[meshes copy];
                    status=ready&&ready.count==frame.draws?render(s,held,&frame,ready):WG3_LIMIT;}
            }
        } @catch(NSException *e){
            (void)e;
            if(s.pending)s.poisoned=YES; // commit status may be uncertain
            status=WG3_DEVICE;
        } @finally{free(held);}
    }
    return status;
}
static int32_t checked_read(WG3Session *s,int64_t sequence,size_t cap,size_t *length) {
    if(s.poisoned||s.pending)return WG3_DEVICE;
    if(!s.frame)return WG3_NO_FRAME;
    if(sequence<=0||(uint64_t)sequence!=s.sequence)return WG3_STALE;
    const size_t n=(size_t)s.width*s.height*4u;
    if(cap<n||cap>WG3_MAX_READ)return WG3_CAP;
    if(s.frame.length!=n)return WG3_DEVICE;
    *length=n;return WG3_OK;
}
int32_t wg_graphics_readback_length(int64_t session,int64_t sequence,size_t cap,size_t *length) {
    if(!length)return WG3_INVALID;*length=0;int32_t status=WG3_DEVICE;
    @autoreleasepool {
        WG3Session *s=lookup(session,&status);if(!s)return status;
        @try{status=checked_read(s,sequence,cap,length);}
        @catch(NSException *e){(void)e;*length=0;status=WG3_DEVICE;}
    }return status;
}
int32_t wg_graphics_readback(int64_t session,int64_t sequence,uint8_t *out,size_t cap,size_t *written) {
    if(!written)return WG3_INVALID;*written=0;
    if(!out)return WG3_INVALID;int32_t status=WG3_DEVICE;
    @autoreleasepool {
        WG3Session *s=lookup(session,&status);if(!s)return status;
        @try {
            size_t size=0;status=checked_read(s,sequence,cap,&size);
            if(status==WG3_OK){const void *bytes=s.frame.bytes;if(!bytes)status=WG3_DEVICE;else{memcpy(out,bytes,size);*written=size;}}
        } @catch(NSException *e){(void)e;*written=0;status=WG3_DEVICE;}
    }return status;
}
int32_t wg_graphics_retire(int64_t session,int64_t resource) {
    int32_t status=WG3_DEVICE;
    @autoreleasepool {
        WG3Session *s=lookup(session,&status);if(!s)return status;
        if(s.poisoned||s.pending)return WG3_DEVICE;
        @try {
            if(resource<=0||!mesh_at(s,(uint64_t)resource))status=WG3_STALE;
            else{s.resources[(NSUInteger)((uint64_t)resource%16u-1u)]=[NSNull null];status=WG3_OK;}
        } @catch(NSException *e){(void)e;status=WG3_DEVICE;}
    }return status;
}
int32_t wg_graphics_close(int64_t session) {
    int32_t status=WG3_DEVICE;
    @autoreleasepool {
        __attribute__((objc_precise_lifetime)) WG3Session *s=lookup(session,&status);if(!s)return status;
        @try {
            if(s.pending&&!terminal(s.pending.command))return WG3_BUSY;
            s.pending=nil;
            // Only the exact owner can reach removal; keep strong local s
            // until unlock and method return, so ARC retirement is outside lock.
            status=WG3_STALE;pthread_mutex_lock(&registry);
            for(unsigned i=0;i<WG3_SESSIONS;++i)if(sessions[i]==s){sessions[i]=nil;slotOwner[i]=0;orphaned[i]=false;status=WG3_OK;break;}
            pthread_mutex_unlock(&registry);
        } @catch(NSException *e){(void)e;status=WG3_DEVICE;}
    }return status;
}

#ifdef WG3_MAINTAINER_WITNESS
int32_t wg_graphics_maintainer_witness(int64_t session,Wg3MetalWitness *out) {
    if(!out)return WG3_INVALID;int32_t status=WG3_DEVICE;
    @autoreleasepool {
        WG3Session *s=lookup(session,&status);if(!s)return status;
        if(s.poisoned||s.pending||!s.frame||!s.sequence)return WG3_NO_FRAME;
        uint32_t live=0;
        for(unsigned i=0;i<WG3_RESOURCE_SLOTS;++i)if(s.resources[i]!=[NSNull null])++live;
        const Wg3MetalWitness r={WG3_BACKEND_METAL,1,s.pitch,(uint32_t)s.frame.length,live,s.sequence,s.uploads};
        *out=r;
    }return WG3_OK;
}
#endif
