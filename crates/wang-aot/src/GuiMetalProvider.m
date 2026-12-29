// Compiler-owned maintainer prototype; not a Wang raw FFI API.
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#include <pthread.h>
#include <stdlib.h>
#include <string.h>
#include "GuiMetalProvider.h"
#define MAX_PIXELS 2097152LL
#define MAX_SURFACES 4
#define MAX_AGGREGATE_PIXELS 8388608ULL
#define MAX_COMMANDS 4096
#define MAX_PACKET (32+96*MAX_COMMANDS)
#define MAX_TEXTURES 16
#define MAX_SURFACE_TEXTURE_PIXELS 8388608ULL
#define MAX_PROCESS_TEXTURE_PIXELS 16777216ULL
typedef struct { float x,y,r,g,b,a,u,v; } Vertex;
typedef struct { int64_t ax,ay,bx,by,cx,cy; uint32_t clipx,clipy,clipw,cliph,rgb,u0,v0,u1,v1,u2,v2; uint64_t texture; uint8_t kind,alpha,sampler; } Command;
static uint16_t u16(const uint8_t *p){return (uint16_t)p[0]|(uint16_t)p[1]<<8;}
static uint32_t u32(const uint8_t *p){return (uint32_t)p[0]|(uint32_t)p[1]<<8|(uint32_t)p[2]<<16|(uint32_t)p[3]<<24;}
static uint64_t u64(const uint8_t *p){return (uint64_t)u32(p)|((uint64_t)u32(p+4)<<32);}
static int64_t i32(const uint8_t *p){uint32_t u=u32(p);return u&0x80000000U?(int64_t)u-4294967296LL:(int64_t)u;}
static int64_t min3(int64_t a,int64_t b,int64_t c){return MIN(a,MIN(b,c));}
static int64_t max3(int64_t a,int64_t b,int64_t c){return MAX(a,MAX(b,c));}
static bool coord(int64_t n){return n>=-1000000&&n<=1000000;}
static bool q8(int64_t n){return n>=-256000000&&n<=256000000;}
static bool parse(const uint8_t *p,size_t n,uint32_t w,uint32_t h,Command *commands,uint32_t *count,uint32_t *clear){
    if(!p||n<32||n>MAX_PACKET||memcmp(p,"WGDL",4)||u16(p+6)!=32||u32(p+8)!=w||u32(p+12)!=h||u32(p+28))return false;
    uint16_t version=u16(p+4);uint32_t stride=0;if(version==1&&u32(p+24)==0)stride=48;else if(version==2&&u32(p+24)==96)stride=96;else return false;
    uint32_t k=u32(p+16),c=u32(p+20);if(k>MAX_COMMANDS||n!=32+(size_t)k*stride||c>0xffffff)return false;
    for(uint32_t i=0;i<k;i++){
        const uint8_t *r=p+32+i*stride;Command a={.kind=r[0],.alpha=r[1],.rgb=u32(r+4),.ax=i32(r+8),.ay=i32(r+12),.bx=i32(r+16),.by=i32(r+20),.cx=i32(r+24),.cy=i32(r+28),.clipx=u32(r+32),.clipy=u32(r+36),.clipw=u32(r+40),.cliph=u32(r+44)};
        if(r[3]||a.rgb>0xffffff||!a.alpha||!a.clipw||!a.cliph||a.clipx>w||a.clipy>h||a.clipw>w-a.clipx||a.cliph>h-a.clipy)return false;
        int64_t l=a.clipx,t=a.clipy,right=l+a.clipw,bottom=t+a.cliph;
        if(a.kind==3){if(version!=2||r[2]>1)return false;a.sampler=r[2];a.texture=u64(r+48);a.u0=u32(r+56);a.v0=u32(r+60);a.u1=u32(r+64);a.v1=u32(r+68);a.u2=u32(r+72);a.v2=u32(r+76);
            if(!a.texture||a.texture>INT64_MAX||a.u0>65536||a.v0>65536||a.u1>65536||a.v1>65536||a.u2>65536||a.v2>65536||!q8(a.ax)||!q8(a.ay)||!q8(a.bx)||!q8(a.by)||!q8(a.cx)||!q8(a.cy))return false;for(int j=80;j<96;j++)if(r[j])return false;
            l*=256;t*=256;right*=256;bottom*=256;
        }else{if(r[2]||!coord(a.ax)||!coord(a.ay)||!coord(a.bx)||!coord(a.by)||!coord(a.cx)||!coord(a.cy))return false;if(version==2)for(int j=48;j<96;j++)if(r[j])return false;}
        if(a.kind==1){if(a.ax<l||a.ay<t||a.bx>right||a.by>bottom||a.bx<=a.ax||a.by<=a.ay||a.cx||a.cy)return false;}
        else if(a.kind==2||a.kind==3){if((a.bx-a.ax)*(a.cy-a.ay)==(a.by-a.ay)*(a.cx-a.ax)||max3(a.ax,a.bx,a.cx)<=l||max3(a.ay,a.by,a.cy)<=t||min3(a.ax,a.bx,a.cx)>=right||min3(a.ay,a.by,a.cy)>=bottom)return false;}
        else return false;
        commands[i]=a;
    }*count=k;*clear=c;return true;
}
@interface WGSurface : NSObject
@property uint32_t width,height;
@property BOOL lost;
@property uint64_t owner,handle;
@property(strong) id<MTLDevice> device;
@property(strong) id<MTLCommandQueue> queue;
@property(strong) id<MTLRenderPipelineState> pipeline;
@property(strong) id<MTLRenderPipelineState> texturedPipeline;
@property(strong) NSMutableDictionary<NSNumber *,id<MTLTexture>> *textures;
@property uint64_t texturePixels;
@property(strong) id<MTLTexture> frame;
@end
@implementation WGSurface
@end
static WGSurface *slots[MAX_SURFACES];
static pthread_mutex_t mutex=PTHREAD_MUTEX_INITIALIZER;
static uint64_t nonce=0,serial=0,allocated=0,textureAllocated=0;
static uint64_t owner(void){uint64_t id=0;return pthread_threadid_np(NULL,&id)?0:id;}
static int find(int64_t handle,WGSurface **out){
    if(handle<=0)return WG_STALE;for(int i=0;i<MAX_SURFACES;i++)if(slots[i]&&slots[i].handle==(uint64_t)handle){if(!owner()||slots[i].owner!=owner())return WG_OWNER;*out=slots[i];return WG_OK;}return WG_STALE;
}
static id<MTLRenderPipelineState> pipeline(id<MTLDevice> d,id<MTLLibrary> lib,bool textured){
    NSError *error=nil;MTLRenderPipelineDescriptor *desc=[MTLRenderPipelineDescriptor new];desc.vertexFunction=[lib newFunctionWithName:@"wg_v"];desc.fragmentFunction=[lib newFunctionWithName:textured?@"wg_tex":@"wg_f"];if(!desc.vertexFunction||!desc.fragmentFunction)return nil;
    MTLRenderPipelineColorAttachmentDescriptor *color=desc.colorAttachments[0];color.pixelFormat=MTLPixelFormatRGBA8Unorm;color.blendingEnabled=YES;color.rgbBlendOperation=MTLBlendOperationAdd;color.sourceRGBBlendFactor=MTLBlendFactorSourceAlpha;color.destinationRGBBlendFactor=MTLBlendFactorOneMinusSourceAlpha;color.alphaBlendOperation=MTLBlendOperationAdd;color.sourceAlphaBlendFactor=MTLBlendFactorOne;color.destinationAlphaBlendFactor=MTLBlendFactorOneMinusSourceAlpha;
    return [d newRenderPipelineStateWithDescriptor:desc error:&error];
}
static id<MTLLibrary> shaders(id<MTLDevice> d){
    NSString *source=@"#include <metal_stdlib>\nusing namespace metal;\n"
    "struct V{packed_float2 p;packed_float4 c;packed_float2 uv;};struct O{float4 position [[position]];float4 color;float2 uv;};"
    "vertex O wg_v(const device V* vs [[buffer(0)]],constant float2& size [[buffer(1)]],uint id [[vertex_id]]){O o;float2 n=float2(vs[id].p)/size;o.position=float4(n.x*2-1,1-n.y*2,0,1);o.color=float4(vs[id].c);o.uv=float2(vs[id].uv);return o;}"
    "fragment float4 wg_f(O in [[stage_in]]){return in.color;}"
    "float4 pm(float4 c){return float4(c.rgb*c.a,c.a);}"
    "fragment float4 wg_tex(O in [[stage_in]],texture2d<float> image [[texture(0)]],constant int& mode [[buffer(0)]]){"
    "float4 c; if(mode==0){constexpr sampler s(coord::normalized,address::clamp_to_edge,filter::nearest);c=image.sample(s,in.uv);}else{"
    "int2 dim=int2(image.get_width(),image.get_height());float2 p=in.uv*float2(dim)-0.5;int2 q=int2(floor(p));float2 f=fract(p);int2 lo=int2(0),hi=dim-1;"
    "float4 a=pm(image.read(uint2(clamp(q,lo,hi))));float4 b=pm(image.read(uint2(clamp(q+int2(1,0),lo,hi))));float4 d=pm(image.read(uint2(clamp(q+int2(0,1),lo,hi))));float4 e=pm(image.read(uint2(clamp(q+int2(1,1),lo,hi))));"
    "float4 r=mix(mix(a,b,f.x),mix(d,e,f.x),f.y);c=float4(r.a>0?r.rgb/r.a:float3(0),r.a);}return float4(c.rgb*in.color.rgb,c.a*in.color.a);}";
    NSError *error=nil;return [d newLibraryWithSource:source options:nil error:&error];
}
int32_t wg_gui_open(int32_t width,int32_t height,int32_t backend,int32_t mode,int64_t *out){
    if(!out)return WG_INVALID;*out=0;if(backend!=1||mode!=0)return WG_UNSUPPORTED;if(width<1||height<1||width>4096||height>4096||(int64_t)width*height>MAX_PIXELS)return WG_LIMIT;
    int code=WG_DEVICE;@autoreleasepool{pthread_mutex_lock(&mutex);@try {uint64_t pixels=(uint64_t)width*height;uint64_t thread=owner();int index=-1;
        for(int i=0;i<MAX_SURFACES;i++)if(!slots[i]){index=i;break;}
        if(index<0||allocated+pixels>MAX_AGGREGATE_PIXELS||serial>=UINT32_MAX)code=WG_LIMIT;
        else if(thread){id<MTLDevice> device=MTLCreateSystemDefaultDevice();id<MTLCommandQueue> queue=[device newCommandQueue];id<MTLLibrary> lib=shaders(device);id<MTLRenderPipelineState> state=pipeline(device,lib,false);id<MTLRenderPipelineState> textureState=pipeline(device,lib,true);
            if(device&&queue&&state&&textureState){if(!nonce){uint32_t v=0;arc4random_buf(&v,sizeof(v));nonce=(v&0x7fffffffU);if(!nonce)nonce=1;}uint64_t token=(nonce<<32)|++serial;WGSurface *s=[WGSurface new];s.width=width;s.height=height;s.owner=thread;s.handle=token;s.device=device;s.queue=queue;s.pipeline=state;s.texturedPipeline=textureState;s.textures=[NSMutableDictionary new];slots[index]=s;allocated+=pixels;*out=(int64_t)token;code=WG_OK;}}
        }@catch(NSException *e){(void)e;code=WG_DEVICE;}@finally{pthread_mutex_unlock(&mutex);}
    }return code;
}
static Vertex vertex(int64_t x,int64_t y,Command c){return (Vertex){(float)x,(float)y,((c.rgb>>16)&255)/255.0f,((c.rgb>>8)&255)/255.0f,(c.rgb&255)/255.0f,c.alpha/255.0f,0,0};}
static Vertex textured_vertex(int64_t x,int64_t y,uint32_t u,uint32_t v,Command c){Vertex result=vertex(x,y,c);result.x/=256.0f;result.y/=256.0f;result.u=u/65536.0f;result.v=v/65536.0f;return result;}
static int render(WGSurface *s,const Command *cmd,uint32_t count,uint32_t clear){
    // Complete resource admission before any render target/encoder allocation.
    for(uint32_t i=0;i<count;i++)if(cmd[i].kind==3&&!s.textures[@(cmd[i].texture)])return WG_STALE;
    MTLTextureDescriptor *td=[MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm width:s.width height:s.height mipmapped:NO];td.storageMode=MTLStorageModeShared;td.usage=MTLTextureUsageRenderTarget;
    id<MTLTexture> candidate=[s.device newTextureWithDescriptor:td];if(!candidate)return WG_DEVICE;
    id<MTLBuffer> vertices=count?[s.device newBufferWithLength:(NSUInteger)count*6*sizeof(Vertex) options:MTLResourceStorageModeShared]:nil;if(count&&!vertices)return WG_DEVICE;
    Vertex *v=vertices.contents;
    for(uint32_t i=0;i<count;i++){Command c=cmd[i];Vertex *dst=v+i*6;if(c.kind==1){dst[0]=vertex(c.ax,c.ay,c);dst[1]=vertex(c.bx,c.ay,c);dst[2]=vertex(c.ax,c.by,c);dst[3]=dst[2];dst[4]=dst[1];dst[5]=vertex(c.bx,c.by,c);}else if(c.kind==3){dst[0]=textured_vertex(c.ax,c.ay,c.u0,c.v0,c);dst[1]=textured_vertex(c.bx,c.by,c.u1,c.v1,c);dst[2]=textured_vertex(c.cx,c.cy,c.u2,c.v2,c);dst[3]=dst[4]=dst[5]=dst[2];}else{dst[0]=vertex(c.ax,c.ay,c);dst[1]=vertex(c.bx,c.by,c);dst[2]=vertex(c.cx,c.cy,c);dst[3]=dst[4]=dst[5]=dst[2];}}
    MTLRenderPassDescriptor *pass=[MTLRenderPassDescriptor renderPassDescriptor];MTLRenderPassColorAttachmentDescriptor *a=pass.colorAttachments[0];a.texture=candidate;a.loadAction=MTLLoadActionClear;a.storeAction=MTLStoreActionStore;a.clearColor=MTLClearColorMake(((clear>>16)&255)/255.0,((clear>>8)&255)/255.0,(clear&255)/255.0,1);
    id<MTLCommandBuffer> buffer=[s.queue commandBuffer];id<MTLRenderCommandEncoder> enc=[buffer renderCommandEncoderWithDescriptor:pass];if(!buffer||!enc)return WG_DEVICE;
    [enc setRenderPipelineState:s.pipeline];[enc setCullMode:MTLCullModeNone];float size[2]={(float)s.width,(float)s.height};[enc setVertexBytes:size length:sizeof(size) atIndex:1];if(count)[enc setVertexBuffer:vertices offset:0 atIndex:0];
    for(uint32_t i=0;i<count;i++){Command c=cmd[i];if(c.kind==3){[enc setRenderPipelineState:s.texturedPipeline];[enc setFragmentTexture:s.textures[@(c.texture)] atIndex:0];int mode=c.sampler;[enc setFragmentBytes:&mode length:sizeof(mode) atIndex:0];}else{[enc setRenderPipelineState:s.pipeline];}[enc setScissorRect:(MTLScissorRect){c.clipx,c.clipy,c.clipw,c.cliph}];[enc drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:i*6 vertexCount:c.kind==1?6:3];}
    [enc endEncoding];[buffer commit];[buffer waitUntilCompleted];if(buffer.status!=MTLCommandBufferStatusCompleted)return WG_DEVICE;s.frame=candidate;return WG_OK;
}
int32_t wg_gui_submit(int64_t handle,const uint8_t *packet,size_t length){
    if(!packet||length<32||length>MAX_PACKET)return WG_INVALID;int code=WG_DEVICE;@autoreleasepool{pthread_mutex_lock(&mutex);WGSurface *s=nil;uint8_t *copy=NULL;Command *commands=NULL;
        @try {code=find(handle,&s);
            if(code==WG_OK&&s.lost){code=WG_DEVICE;}
            else if(code==WG_OK){copy=malloc(length);commands=calloc(MAX_COMMANDS,sizeof(Command));if(!copy||!commands)code=WG_LIMIT;else{memcpy(copy,packet,length);uint32_t count=0,clear=0;if(!parse(copy,length,s.width,s.height,commands,&count,&clear))code=WG_INVALID;else{code=render(s,commands,count,clear);if(code==WG_DEVICE){s.lost=YES;s.frame=nil;}}}}
        }@catch(NSException *e){(void)e;if(s){s.lost=YES;s.frame=nil;}code=WG_DEVICE;}@finally{free(commands);free(copy);pthread_mutex_unlock(&mutex);}
    }return code;
}
static int checked_length(WGSurface *s,size_t cap,size_t *n){
    if(s.lost)return WG_DEVICE;if(!s.frame)return WG_NO_FRAME;size_t size=(size_t)s.width*s.height*4;if(cap<size||cap>MAX_PIXELS*4)return WG_CAP;*n=size;return WG_OK;
}
int32_t wg_gui_readback_length(int64_t handle,size_t cap,size_t *length){
    if(!length)return WG_INVALID;*length=0;int code=WG_DEVICE;@autoreleasepool{pthread_mutex_lock(&mutex);WGSurface *s=nil;
        @try{code=find(handle,&s);if(code==WG_OK)code=checked_length(s,cap,length);}@catch(NSException *e){(void)e;code=WG_DEVICE;*length=0;}@finally{pthread_mutex_unlock(&mutex);}
    }return code;
}
int32_t wg_gui_readback(int64_t handle,uint8_t *out,size_t cap,size_t *written){
    if(!written)return WG_INVALID;*written=0;int code=WG_DEVICE;@autoreleasepool{pthread_mutex_lock(&mutex);WGSurface *s=nil;
        @try{code=find(handle,&s);if(code==WG_OK){size_t size=0;code=checked_length(s,cap,&size);if(code==WG_OK&&!out)code=WG_INVALID;else if(code==WG_OK){[s.frame getBytes:out bytesPerRow:(NSUInteger)s.width*4 fromRegion:MTLRegionMake2D(0,0,s.width,s.height) mipmapLevel:0];*written=size;}}}
        @catch(NSException *e){(void)e;if(s){s.lost=YES;s.frame=nil;}code=WG_DEVICE;*written=0;}@finally{pthread_mutex_unlock(&mutex);}
    }return code;
}
int32_t wg_gui_close(int64_t handle){int code=WG_DEVICE;@autoreleasepool{pthread_mutex_lock(&mutex);WGSurface *s=nil;@try{code=find(handle,&s);if(code==WG_OK){for(int i=0;i<MAX_SURFACES;i++)if(slots[i]==s){allocated-=(uint64_t)s.width*s.height;textureAllocated-=s.texturePixels;[s.textures removeAllObjects];s.texturePixels=0;slots[i]=nil;break;}}}@catch(NSException *e){(void)e;code=WG_DEVICE;}@finally{pthread_mutex_unlock(&mutex);}}return code;}

int32_t wg_gui_texture_upload(int64_t surface,int32_t width,int32_t height,const uint8_t *rgba,size_t length,int64_t *out){
    if(!out)return WG_INVALID;*out=0;if(width<1||height<1||width>4096||height>4096||(int64_t)width*height>MAX_PIXELS)return WG_LIMIT;uint64_t pixels=(uint64_t)width*height;if(!rgba||length!=pixels*4)return WG_INVALID;
    int code=WG_DEVICE;@autoreleasepool{pthread_mutex_lock(&mutex);WGSurface *s=nil;uint8_t *staged=NULL;@try{code=find(surface,&s);if(code==WG_OK&&s.lost)code=WG_DEVICE;else if(code==WG_OK){
        if(s.textures.count>=MAX_TEXTURES||s.texturePixels+pixels>MAX_SURFACE_TEXTURE_PIXELS||textureAllocated+pixels>MAX_PROCESS_TEXTURE_PIXELS||serial>=UINT32_MAX)code=WG_LIMIT;
        else{staged=malloc(length);if(!staged){code=WG_LIMIT;}else{memcpy(staged,rgba,length);MTLTextureDescriptor *desc=[MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm width:width height:height mipmapped:NO];desc.storageMode=MTLStorageModeShared;desc.usage=MTLTextureUsageShaderRead;id<MTLTexture> texture=[s.device newTextureWithDescriptor:desc];if(!texture)code=WG_DEVICE;else{[texture replaceRegion:MTLRegionMake2D(0,0,width,height) mipmapLevel:0 withBytes:staged bytesPerRow:(NSUInteger)width*4];uint64_t token=(nonce<<32)|++serial;s.textures[@(token)]=texture;s.texturePixels+=pixels;textureAllocated+=pixels;*out=token;code=WG_OK;}}}
    }}@catch(NSException *e){(void)e;code=WG_DEVICE;}@finally{free(staged);pthread_mutex_unlock(&mutex);}}return code;
}
int32_t wg_gui_texture_close(int64_t surface,int64_t texture){if(texture<=0)return WG_STALE;int code=WG_DEVICE;@autoreleasepool{pthread_mutex_lock(&mutex);WGSurface*s=nil;@try{code=find(surface,&s);if(code==WG_OK){NSNumber*key=@((uint64_t)texture);id<MTLTexture> item=s.textures[key];if(!item)code=WG_STALE;else{uint64_t pixels=(uint64_t)item.width*item.height;s.texturePixels-=pixels;textureAllocated-=pixels;[s.textures removeObjectForKey:key];}}}@catch(NSException*e){(void)e;code=WG_DEVICE;}@finally{pthread_mutex_unlock(&mutex);}}return code;}
