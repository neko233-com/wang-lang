/* Isolated Windows stock0 WGDL v1 provider candidate. Maintainer headers
 * compile a fixed C ABI; no user SDK, runtime D3DCompile, raw Wang pointers,
 * arbitrary DLL/symbol selection or implicit backend fallback. */
#define COBJMACROS
#define WIDL_C_INLINE_WRAPPERS
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <d3d12.h>
#include <dxgi1_4.h>
#include <bcrypt.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <string.h>
#include "GuiD3d12Provider.h"
#include "GuiD3d12Shaders.h"
#include "GuiD3d12TextureShaders.h"
#define MAX_PIXELS 2097152ULL
#define MAX_SURFACES 4
#define MAX_AGGREGATE_PIXELS 8388608ULL
#define MAX_COMMANDS 4096
#define MAX_PACKET (32+96*MAX_COMMANDS)
#define MAX_TEXTURES 16
#define MAX_TEXTURE_PIXELS_SURFACE 8388608ULL
#define MAX_TEXTURE_PIXELS_PROCESS 16777216ULL
#define MAX_READBACK (8U*1024U*1024U)
#define WAIT_MS 5000U
#define RELEASE(x) do { if(x){IUnknown_Release((IUnknown*)(x));(x)=NULL;} }while(0)
static const GUID iid_factory4={0x1bc6ea02,0xef36,0x464f,{0xbf,0x0c,0x21,0xca,0x39,0xe5,0x16,0x8a}};
static const GUID iid_adapter1={0x29038f61,0x3839,0x4626,{0x91,0xfd,0x08,0x68,0x79,0x01,0x1a,0x05}};
static const GUID iid_device={0x189819f1,0x1db6,0x4b57,{0xbe,0x54,0x18,0x21,0x33,0x9b,0x85,0xf7}};
static const GUID iid_queue={0x0ec870a6,0x5d7e,0x4c22,{0x8c,0xfc,0x5b,0xaa,0xe0,0x76,0x16,0xed}};
static const GUID iid_allocator={0x6102dee4,0xaf59,0x4b09,{0xb9,0x99,0xb4,0x4d,0x73,0xf0,0x9b,0x24}};
static const GUID iid_list={0x5b160d0f,0xac1b,0x4185,{0x8b,0xa8,0xb3,0xae,0x42,0xa5,0xa4,0x55}};
static const GUID iid_fence={0x0a753dcf,0xc4d8,0x4b91,{0xad,0xf6,0xbe,0x5a,0x60,0xd9,0x5a,0x76}};
static const GUID iid_resource={0x696442be,0xa72e,0x4059,{0xbc,0x79,0x5b,0x5c,0x98,0x04,0x0f,0xad}};
static const GUID iid_heap={0x8efb471d,0x616c,0x4f49,{0x90,0xf7,0x12,0x7b,0xb7,0x63,0xfa,0x51}};
static const GUID iid_root={0xc54a6b66,0x72df,0x4ee8,{0x8b,0xe5,0xa9,0x46,0xa1,0x42,0x92,0x14}};
static const GUID iid_pipeline={0x765a30f3,0xf624,0x4c6f,{0xa8,0x28,0xac,0xe9,0x48,0x62,0x24,0x45}};
typedef struct {int64_t ax,ay,bx,by,cx,cy;uint32_t clipx,clipy,clipw,cliph,rgb,u0,v0,u1,v1,u2,v2;uint64_t texture;uint8_t kind,alpha,sampler,texture_slot;} Command;
static uint16_t u16(const uint8_t*p){return (uint16_t)p[0]|(uint16_t)p[1]<<8;}
static uint32_t u32(const uint8_t*p){return (uint32_t)p[0]|(uint32_t)p[1]<<8|(uint32_t)p[2]<<16|(uint32_t)p[3]<<24;}
static uint64_t u64(const uint8_t*p){return (uint64_t)u32(p)|((uint64_t)u32(p+4)<<32);}
static int64_t i32(const uint8_t*p){uint32_t v=u32(p);return v&0x80000000U?(int64_t)v-4294967296LL:(int64_t)v;}
static int64_t min3(int64_t a,int64_t b,int64_t c){int64_t m=a<b?a:b;return m<c?m:c;}
static int64_t max3(int64_t a,int64_t b,int64_t c){int64_t m=a>b?a:b;return m>c?m:c;}
static bool coord(int64_t n){return n>=-1000000&&n<=1000000;}
static int parse(const uint8_t*p,size_t n,uint32_t w,uint32_t h,Command*cmd,uint32_t*count,uint32_t*clear){
 if(!p||n<32||n>MAX_PACKET||memcmp(p,"WGDL",4)||u16(p+6)!=32||u32(p+8)!=w||u32(p+12)!=h||u32(p+28))return WG_INVALID;
 uint32_t version=u16(p+4),stride=version==1?48:96;if(version!=1&&version!=2)return WG_UNSUPPORTED;
 if(u32(p+24)!=(version==1?0:96))return WG_INVALID;
 uint32_t k=u32(p+16),color=u32(p+20);if(k>MAX_COMMANDS||n!=32+(size_t)k*stride||color>0xffffff)return WG_INVALID;
 for(uint32_t i=0;i<k;i++){
  const uint8_t*r=p+32+i*stride;Command a={.kind=r[0],.alpha=r[1],.rgb=u32(r+4),.ax=i32(r+8),.ay=i32(r+12),.bx=i32(r+16),.by=i32(r+20),.cx=i32(r+24),.cy=i32(r+28),.clipx=u32(r+32),.clipy=u32(r+36),.clipw=u32(r+40),.cliph=u32(r+44)};
  if(r[3]||a.rgb>0xffffff||!a.alpha||!a.clipw||!a.cliph||a.clipx>w||a.clipy>h||a.clipw>w-a.clipx||a.cliph>h-a.clipy)return WG_INVALID;
  int64_t l=a.clipx,t=a.clipy,right=l+a.clipw,bottom=t+a.cliph;
  if(a.kind==3){if(version!=2||r[2]>1)return WG_INVALID;a.sampler=r[2];a.texture=u64(r+48);a.u0=u32(r+56);a.v0=u32(r+60);a.u1=u32(r+64);a.v1=u32(r+68);a.u2=u32(r+72);a.v2=u32(r+76);
   if(!a.texture||a.texture>INT64_MAX||a.u0>65536||a.v0>65536||a.u1>65536||a.v1>65536||a.u2>65536||a.v2>65536)return WG_INVALID;
   for(unsigned j=80;j<96;j++)if(r[j])return WG_INVALID;
   int64_t xy[]={a.ax,a.ay,a.bx,a.by,a.cx,a.cy};for(unsigned j=0;j<6;j++)if(xy[j]<-256000000LL||xy[j]>256000000LL)return WG_INVALID;
   l*=256;t*=256;right*=256;bottom*=256;
  }else{
   if(r[2]||!coord(a.ax)||!coord(a.ay)||!coord(a.bx)||!coord(a.by)||!coord(a.cx)||!coord(a.cy))return WG_INVALID;
   if(version==2)for(unsigned j=48;j<96;j++)if(r[j])return WG_INVALID;
  }
  if(a.kind==1){if(a.ax<l||a.ay<t||a.bx>right||a.by>bottom||a.bx<=a.ax||a.by<=a.ay||a.cx||a.cy)return WG_INVALID;}
  else if(a.kind==2||a.kind==3){if((a.bx-a.ax)*(a.cy-a.ay)==(a.by-a.ay)*(a.cx-a.ax)||max3(a.ax,a.bx,a.cx)<=l||max3(a.ay,a.by,a.cy)<=t||min3(a.ax,a.bx,a.cx)>=right||min3(a.ay,a.by,a.cy)>=bottom)return WG_INVALID;}
  else return WG_INVALID;
  cmd[i]=a;
 }*count=k;*clear=color;return WG_OK;
}
typedef struct {uint64_t handle,pixels;ID3D12Resource *image,*upload;} Texture;
typedef struct {
 uint64_t handle,owner,fence_value;uint32_t width,height;bool lost,has_frame,pending,signal_ok;
 ID3D12Device *device;ID3D12CommandQueue *queue;ID3D12CommandAllocator *allocator;ID3D12GraphicsCommandList *list;ID3D12Fence *fence;
 ID3D12Resource *color,*readback;ID3D12DescriptorHeap *heap;ID3D12RootSignature *root;ID3D12PipelineState *pipeline;Command *commands;
 ID3D12DescriptorHeap *srv_heap;ID3D12RootSignature *texture_root;ID3D12PipelineState *texture_pipeline;UINT srv_stride;
 Texture textures[MAX_TEXTURES];uint64_t texture_pixels;
 HANDLE event;D3D12_CPU_DESCRIPTOR_HANDLE rtv;D3D12_PLACED_SUBRESOURCE_FOOTPRINT footprint;D3D12_RESOURCE_STATES color_state;size_t readback_bytes;
} Surface;
static SRWLOCK registry=SRWLOCK_INIT;
static Surface surfaces[MAX_SURFACES];
static uint64_t allocated=0,serial=0,owner_serial=0,nonce=0,allocated_texture=0;
static DWORD owner_tls=TLS_OUT_OF_INDEXES;
/* TLS token prevents a recycled OS thread ID from acquiring an old handle.
 * Called only with exclusive registry lock; no token or RNG fallback. */
static uint64_t owner(bool create){if(owner_tls==TLS_OUT_OF_INDEXES){if(!create)return 0;owner_tls=TlsAlloc();if(owner_tls==TLS_OUT_OF_INDEXES)return 0;}
 uintptr_t id=(uintptr_t)TlsGetValue(owner_tls);if(id||!create)return id;if(owner_serial>=INT64_MAX)return 0;id=(uintptr_t)++owner_serial;if(!TlsSetValue(owner_tls,(void*)id))return 0;return id;}
static int find(int64_t handle,Surface **out){if(handle<=0)return WG_STALE;for(unsigned i=0;i<MAX_SURFACES;i++)if(surfaces[i].handle==(uint64_t)handle){uint64_t o=owner(false);if(!o||surfaces[i].owner!=o)return WG_OWNER;*out=&surfaces[i];return WG_OK;}return WG_STALE;}
static bool ready_to_release(Surface*s){if(!s->pending)return true;if(FAILED(ID3D12Device_GetDeviceRemovedReason(s->device)))return true;if(!s->signal_ok)return false;uint64_t v=ID3D12Fence_GetCompletedValue(s->fence);if(v==UINT64_MAX||v>=s->fence_value){s->pending=false;return true;}return false;}
static void release_texture(Surface*s,Texture*t){if(t->pixels){allocated_texture-=t->pixels;s->texture_pixels-=t->pixels;}RELEASE(t->upload);RELEASE(t->image);memset(t,0,sizeof *t);}
static void release_surface(Surface*s){for(unsigned i=0;i<MAX_TEXTURES;i++)release_texture(s,&s->textures[i]);RELEASE(s->texture_pipeline);RELEASE(s->texture_root);RELEASE(s->srv_heap);RELEASE(s->pipeline);RELEASE(s->root);RELEASE(s->heap);RELEASE(s->readback);RELEASE(s->color);RELEASE(s->list);RELEASE(s->allocator);RELEASE(s->fence);RELEASE(s->queue);RELEASE(s->device);if(s->event)CloseHandle(s->event);if(s->commands)HeapFree(GetProcessHeap(),0,s->commands);memset(s,0,sizeof *s);}
static bool make_device(Surface*s,int backend){IDXGIFactory4*f=NULL;if(FAILED(CreateDXGIFactory2(0,&iid_factory4,(void**)&f)))return false;
 bool ok=false;if(backend==4){IDXGIAdapter1*a=NULL;if(SUCCEEDED(IDXGIFactory4_EnumWarpAdapter(f,&iid_adapter1,(void**)&a))&&a){DXGI_ADAPTER_DESC1 d;if(SUCCEEDED(IDXGIAdapter1_GetDesc1(a,&d))&&(d.Flags&DXGI_ADAPTER_FLAG_SOFTWARE))ok=SUCCEEDED(D3D12CreateDevice((IUnknown*)a,D3D_FEATURE_LEVEL_11_0,&iid_device,(void**)&s->device));RELEASE(a);}}
 else for(UINT i=0;i<16;i++){IDXGIAdapter1*a=NULL;HRESULT hr=IDXGIFactory4_EnumAdapters1(f,i,&a);if(hr==DXGI_ERROR_NOT_FOUND)break;if(FAILED(hr)||!a)break;DXGI_ADAPTER_DESC1 d;if(SUCCEEDED(IDXGIAdapter1_GetDesc1(a,&d))&&!(d.Flags&DXGI_ADAPTER_FLAG_SOFTWARE))ok=SUCCEEDED(D3D12CreateDevice((IUnknown*)a,D3D_FEATURE_LEVEL_11_0,&iid_device,(void**)&s->device));RELEASE(a);if(ok)break;}
 RELEASE(f);return ok&&s->device;
}
static bool resource(Surface*s,D3D12_HEAP_TYPE heap,const D3D12_RESOURCE_DESC*desc,D3D12_RESOURCE_STATES state,ID3D12Resource**out){D3D12_HEAP_PROPERTIES hp={0};hp.Type=heap;hp.CreationNodeMask=hp.VisibleNodeMask=1;return SUCCEEDED(ID3D12Device_CreateCommittedResource(s->device,&hp,D3D12_HEAP_FLAG_NONE,desc,state,NULL,&iid_resource,(void**)out));}
static bool make_pipeline(Surface*s,ID3D12RootSignature*root,const unsigned char*vs,size_t vn,const unsigned char*frag,size_t fn,ID3D12PipelineState**out){
 D3D12_GRAPHICS_PIPELINE_STATE_DESC ps={0};ps.pRootSignature=root;ps.VS.pShaderBytecode=vs;ps.VS.BytecodeLength=vn;ps.PS.pShaderBytecode=frag;ps.PS.BytecodeLength=fn;
 D3D12_RENDER_TARGET_BLEND_DESC*b=&ps.BlendState.RenderTarget[0];b->BlendEnable=TRUE;b->SrcBlend=D3D12_BLEND_SRC_ALPHA;b->DestBlend=D3D12_BLEND_INV_SRC_ALPHA;b->BlendOp=D3D12_BLEND_OP_ADD;b->SrcBlendAlpha=D3D12_BLEND_ONE;b->DestBlendAlpha=D3D12_BLEND_INV_SRC_ALPHA;b->BlendOpAlpha=D3D12_BLEND_OP_ADD;b->RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
 ps.SampleMask=~0U;ps.RasterizerState.FillMode=D3D12_FILL_MODE_SOLID;ps.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;ps.RasterizerState.DepthClipEnable=TRUE;
 ps.DepthStencilState.DepthFunc=D3D12_COMPARISON_FUNC_ALWAYS;ps.DepthStencilState.StencilReadMask=ps.DepthStencilState.StencilWriteMask=0xff;
 ps.DepthStencilState.FrontFace.StencilFailOp=ps.DepthStencilState.FrontFace.StencilDepthFailOp=ps.DepthStencilState.FrontFace.StencilPassOp=D3D12_STENCIL_OP_KEEP;ps.DepthStencilState.FrontFace.StencilFunc=D3D12_COMPARISON_FUNC_ALWAYS;ps.DepthStencilState.BackFace=ps.DepthStencilState.FrontFace;
 ps.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;ps.NumRenderTargets=1;ps.RTVFormats[0]=DXGI_FORMAT_R8G8B8A8_UNORM;ps.SampleDesc.Count=1;
 return SUCCEEDED(ID3D12Device_CreateGraphicsPipelineState(s->device,&ps,&iid_pipeline,(void**)out));
}
static bool init_textures(Surface*s){
 if(s->texture_pipeline&&s->texture_root&&s->srv_heap)return true;
 ID3D12Device*d=s->device;D3D12_DESCRIPTOR_HEAP_DESC hd={0};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;hd.NumDescriptors=MAX_TEXTURES;hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
 s->srv_stride=ID3D12Device_GetDescriptorHandleIncrementSize(d,hd.Type);
 if(!s->srv_stride||s->srv_stride>4096||FAILED(ID3D12Device_CreateDescriptorHeap(d,&hd,&iid_heap,(void**)&s->srv_heap))||
    FAILED(ID3D12Device_CreateRootSignature(d,0,wg_d3d12_tex_root,sizeof wg_d3d12_tex_root,&iid_root,(void**)&s->texture_root))||
    !make_pipeline(s,s->texture_root,wg_d3d12_tex_vs,sizeof wg_d3d12_tex_vs,wg_d3d12_tex_ps,sizeof wg_d3d12_tex_ps,&s->texture_pipeline)){
   RELEASE(s->texture_pipeline);RELEASE(s->texture_root);RELEASE(s->srv_heap);return false;
 }
 D3D12_CPU_DESCRIPTOR_HANDLE cpu=ID3D12DescriptorHeap_GetCPUDescriptorHandleForHeapStart(s->srv_heap);
 D3D12_GPU_DESCRIPTOR_HANDLE gpu=ID3D12DescriptorHeap_GetGPUDescriptorHandleForHeapStart(s->srv_heap);
 uint64_t span=(MAX_TEXTURES-1)*(uint64_t)s->srv_stride;
 if(!cpu.ptr||!gpu.ptr||cpu.ptr>SIZE_MAX-span||gpu.ptr>UINT64_MAX-span){
   RELEASE(s->texture_pipeline);RELEASE(s->texture_root);RELEASE(s->srv_heap);return false;
 }
 return true;
}
static bool init_surface(Surface*s,int backend){s->commands=HeapAlloc(GetProcessHeap(),0,MAX_COMMANDS*sizeof *s->commands);if(!s->commands||!make_device(s,backend))return false;ID3D12Device*d=s->device;D3D12_COMMAND_QUEUE_DESC q={0};
 if(FAILED(ID3D12Device_CreateCommandQueue(d,&q,&iid_queue,(void**)&s->queue))||FAILED(ID3D12Device_CreateCommandAllocator(d,D3D12_COMMAND_LIST_TYPE_DIRECT,&iid_allocator,(void**)&s->allocator))||FAILED(ID3D12Device_CreateCommandList(d,0,D3D12_COMMAND_LIST_TYPE_DIRECT,s->allocator,NULL,&iid_list,(void**)&s->list))||FAILED(ID3D12GraphicsCommandList_Close(s->list))||FAILED(ID3D12Device_CreateFence(d,0,D3D12_FENCE_FLAG_NONE,&iid_fence,(void**)&s->fence)))return false;
 s->event=CreateEventW(NULL,FALSE,FALSE,NULL);if(!s->event)return false;
 D3D12_RESOURCE_DESC tex={0};tex.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;tex.Width=s->width;tex.Height=s->height;tex.DepthOrArraySize=tex.MipLevels=1;tex.Format=DXGI_FORMAT_R8G8B8A8_UNORM;tex.SampleDesc.Count=1;tex.Flags=D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
 if(!resource(s,D3D12_HEAP_TYPE_DEFAULT,&tex,D3D12_RESOURCE_STATE_RENDER_TARGET,&s->color))return false;s->color_state=D3D12_RESOURCE_STATE_RENDER_TARGET;
 UINT rows=0;UINT64 row=0,total=0;ID3D12Device_GetCopyableFootprints(d,&tex,0,1,0,&s->footprint,&rows,&row,&total);D3D12_SUBRESOURCE_FOOTPRINT fp=s->footprint.Footprint;
 uint64_t width_bytes=(uint64_t)s->width*4,expected=(width_bytes+255)&~255ULL,buffer=expected*s->height;
 if(s->footprint.Offset||fp.Format!=tex.Format||fp.Width!=s->width||fp.Height!=s->height||fp.Depth!=1||rows!=s->height||row!=width_bytes||fp.RowPitch!=expected||total<expected*(s->height-1)+width_bytes||total>buffer||buffer>9U*1024U*1024U)return false;
 D3D12_RESOURCE_DESC buf={0};buf.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;buf.Width=buffer;buf.Height=buf.DepthOrArraySize=buf.MipLevels=1;buf.SampleDesc.Count=1;buf.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;s->readback_bytes=(size_t)buffer;
 if(!resource(s,D3D12_HEAP_TYPE_READBACK,&buf,D3D12_RESOURCE_STATE_COPY_DEST,&s->readback))return false;
 D3D12_DESCRIPTOR_HEAP_DESC hd={0};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_RTV;hd.NumDescriptors=1;
 if(FAILED(ID3D12Device_CreateDescriptorHeap(d,&hd,&iid_heap,(void**)&s->heap)))return false;
 s->rtv=ID3D12DescriptorHeap_GetCPUDescriptorHandleForHeapStart(s->heap);if(!s->rtv.ptr)return false;ID3D12Device_CreateRenderTargetView(d,s->color,NULL,s->rtv);
 if(FAILED(ID3D12Device_CreateRootSignature(d,0,wg_d3d12_root,sizeof wg_d3d12_root,&iid_root,(void**)&s->root)))return false;
 return make_pipeline(s,s->root,wg_d3d12_vs,sizeof wg_d3d12_vs,wg_d3d12_ps,sizeof wg_d3d12_ps,&s->pipeline);
}

int32_t wg_gui_open(int32_t w,int32_t h,int32_t backend,int32_t mode,int64_t*out){if(!out)return WG_INVALID;*out=0;if((backend!=2&&backend!=4)||mode!=0)return WG_UNSUPPORTED;if(w<1||h<1||w>4096||h>4096||(uint64_t)w*h>MAX_PIXELS)return WG_LIMIT;
 int code=WG_DEVICE;AcquireSRWLockExclusive(&registry);uint64_t o=owner(true),pixels=(uint64_t)w*h;Surface*s=NULL;for(unsigned i=0;i<MAX_SURFACES;i++)if(!surfaces[i].handle){s=&surfaces[i];break;}
 if(!s||allocated+pixels>MAX_AGGREGATE_PIXELS||serial>=UINT32_MAX)code=WG_LIMIT;
 else if(o){if(!nonce){uint32_t n=0;if(BCryptGenRandom(NULL,(PUCHAR)&n,sizeof n,BCRYPT_USE_SYSTEM_PREFERRED_RNG)<0)goto done;nonce=n&0x7fffffffU;if(!nonce)nonce=1;}
  s->width=(uint32_t)w;s->height=(uint32_t)h;s->owner=o;if(init_surface(s,backend)){allocated+=pixels;s->handle=(nonce<<32)|++serial;*out=(int64_t)s->handle;code=WG_OK;}else release_surface(s);}
 done:ReleaseSRWLockExclusive(&registry);return code;
}
static void transition(Surface*s,D3D12_RESOURCE_STATES to){if(s->color_state==to)return;D3D12_RESOURCE_BARRIER b={0};b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;b.Transition.pResource=s->color;b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;b.Transition.StateBefore=s->color_state;b.Transition.StateAfter=to;ID3D12GraphicsCommandList_ResourceBarrier(s->list,1,&b);s->color_state=to;}
static void rgba(uint32_t rgb,uint8_t alpha,float*p){p[0]=((rgb>>16)&255)/255.0f;p[1]=((rgb>>8)&255)/255.0f;p[2]=(rgb&255)/255.0f;p[3]=alpha/255.0f;}
static bool submit_list(Surface*s){ID3D12GraphicsCommandList*l=s->list; if(FAILED(ID3D12GraphicsCommandList_Close(l)))return false;ID3D12CommandList* const lists[]={(ID3D12CommandList*)l};ID3D12CommandQueue_ExecuteCommandLists(s->queue,1,lists);s->pending=true;s->signal_ok=false;s->fence_value++;
 if(FAILED(ID3D12CommandQueue_Signal(s->queue,s->fence,s->fence_value)))return false;s->signal_ok=true;
 if(FAILED(ID3D12Fence_SetEventOnCompletion(s->fence,s->fence_value,s->event)))return false;
 if(WaitForSingleObject(s->event,WAIT_MS)!=WAIT_OBJECT_0)return false;
 uint64_t v=ID3D12Fence_GetCompletedValue(s->fence);if(v==UINT64_MAX||v<s->fence_value)return false;s->pending=false;return true;
}
static int texture_index(Surface*s,uint64_t handle){for(unsigned i=0;i<MAX_TEXTURES;i++)if(s->textures[i].handle==handle&&s->textures[i].image)return (int)i;return -1;}
static bool render(Surface*s,Command*cmd,uint32_t count,uint32_t clear){if(s->pending||s->fence_value>=UINT64_MAX-1||FAILED(ID3D12CommandAllocator_Reset(s->allocator))||FAILED(ID3D12GraphicsCommandList_Reset(s->list,s->allocator,s->pipeline)))return false;ID3D12GraphicsCommandList*l=s->list;
 transition(s,D3D12_RESOURCE_STATE_RENDER_TARGET);float bg[4];rgba(clear,255,bg);ID3D12GraphicsCommandList_ClearRenderTargetView(l,s->rtv,bg,0,NULL);
 D3D12_VIEWPORT vp={0,0,(float)s->width,(float)s->height,0,1};ID3D12GraphicsCommandList_OMSetRenderTargets(l,1,&s->rtv,FALSE,NULL);ID3D12GraphicsCommandList_RSSetViewports(l,1,&vp);ID3D12GraphicsCommandList_IASetPrimitiveTopology(l,D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);ID3D12GraphicsCommandList_SetGraphicsRootSignature(l,s->root);
 bool active_texture=false,has_texture=false;for(uint32_t i=0;i<count;i++)if(cmd[i].kind==3){has_texture=true;break;}if(has_texture){ID3D12DescriptorHeap*heaps[]={s->srv_heap};ID3D12GraphicsCommandList_SetDescriptorHeaps(l,1,heaps);}
 for(uint32_t i=0;i<count;i++){Command*a=&cmd[i];bool textured=a->kind==3;
  if(textured!=active_texture){ID3D12GraphicsCommandList_SetPipelineState(l,textured?s->texture_pipeline:s->pipeline);ID3D12GraphicsCommandList_SetGraphicsRootSignature(l,textured?s->texture_root:s->root);active_texture=textured;}
  D3D12_RECT clip={(LONG)a->clipx,(LONG)a->clipy,(LONG)(a->clipx+a->clipw),(LONG)(a->clipy+a->cliph)};ID3D12GraphicsCommandList_RSSetScissorRects(l,1,&clip);
  if(textured){float c[24]={(float)a->ax/256,(float)a->ay/256,(float)a->bx/256,(float)a->by/256,(float)a->cx/256,(float)a->cy/256,0,0,a->u0/65536.0f,a->v0/65536.0f,a->u1/65536.0f,a->v1/65536.0f,a->u2/65536.0f,a->v2/65536.0f,(float)a->sampler,0,0,0,0,0,(float)s->width,(float)s->height,0,0};rgba(a->rgb,a->alpha,c+16);
   D3D12_GPU_DESCRIPTOR_HANDLE h=ID3D12DescriptorHeap_GetGPUDescriptorHandleForHeapStart(s->srv_heap);h.ptr+=(uint64_t)a->texture_slot*s->srv_stride;ID3D12GraphicsCommandList_SetGraphicsRootDescriptorTable(l,1,h);ID3D12GraphicsCommandList_SetGraphicsRoot32BitConstants(l,0,24,c,0);ID3D12GraphicsCommandList_DrawInstanced(l,3,1,0,0);
  }else{float c[16]={(float)a->ax,(float)a->ay,(float)a->bx,(float)a->by,(float)a->cx,(float)a->cy,a->kind==1?1.0f:0.0f,0,0,0,0,0,(float)s->width,(float)s->height,0,0};rgba(a->rgb,a->alpha,c+8);ID3D12GraphicsCommandList_SetGraphicsRoot32BitConstants(l,0,16,c,0);ID3D12GraphicsCommandList_DrawInstanced(l,a->kind==1?6:3,1,0,0);}
 }
 transition(s,D3D12_RESOURCE_STATE_COPY_SOURCE);D3D12_TEXTURE_COPY_LOCATION dst={0},src={0};dst.pResource=s->readback;dst.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;dst.PlacedFootprint=s->footprint;src.pResource=s->color;src.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;ID3D12GraphicsCommandList_CopyTextureRegion(l,&dst,0,0,0,&src,NULL);
 return submit_list(s);
}
int32_t wg_gui_submit(int64_t handle,const uint8_t*packet,size_t length){Surface*s=NULL;AcquireSRWLockExclusive(&registry);int code=find(handle,&s);ReleaseSRWLockExclusive(&registry);if(code!=WG_OK)return code;if(s->lost)return WG_DEVICE;if(!packet||length<32)return WG_INVALID;
 /* Owner-only operations cannot race close; no user callbacks. Global lock is
  * not held during synchronous GPU work, allowing other owners to submit. */
 Command*cmd=s->commands;if(!cmd)return WG_DEVICE;uint32_t count=0,clear=0;code=parse(packet,length,s->width,s->height,cmd,&count,&clear);
 if(code==WG_OK){for(uint32_t i=0;i<count;i++)if(cmd[i].kind==3){int slot=texture_index(s,cmd[i].texture);if(slot<0)return WG_STALE;cmd[i].texture_slot=(uint8_t)slot;}if(render(s,cmd,count,clear))s->has_frame=true;else {s->has_frame=false;s->lost=true;code=WG_DEVICE;}}
 return code;
}
static int checked_length(Surface*s,size_t cap,size_t*out){if(s->lost)return WG_DEVICE;if(!s->has_frame)return WG_NO_FRAME;size_t n=(size_t)s->width*s->height*4;if(cap<1||cap>MAX_READBACK||n>cap)return WG_CAP;*out=n;return WG_OK;}
int32_t wg_gui_readback_length(int64_t handle,size_t cap,size_t*out){if(!out)return WG_INVALID;*out=0;Surface*s=NULL;AcquireSRWLockExclusive(&registry);int code=find(handle,&s);ReleaseSRWLockExclusive(&registry);return code==WG_OK?checked_length(s,cap,out):code;}
int32_t wg_gui_readback(int64_t handle,uint8_t*out,size_t cap,size_t*written){if(!written)return WG_INVALID;*written=0;Surface*s=NULL;AcquireSRWLockExclusive(&registry);int code=find(handle,&s);ReleaseSRWLockExclusive(&registry);if(code!=WG_OK)return code;size_t n=0;code=checked_length(s,cap,&n);if(code!=WG_OK)return code;if(!out)return WG_INVALID;void*p=NULL;size_t row=(size_t)s->width*4,pitch=s->footprint.Footprint.RowPitch;D3D12_RANGE range={0,pitch*(s->height-1)+row};
 HRESULT hr=ID3D12Resource_Map(s->readback,0,&range,&p);if(FAILED(hr)||!p){if(SUCCEEDED(hr)){D3D12_RANGE none={0,0};ID3D12Resource_Unmap(s->readback,0,&none);}s->lost=true;s->has_frame=false;return WG_DEVICE;}
 for(uint32_t y=0;y<s->height;y++)memcpy(out+y*row,(uint8_t*)p+y*pitch,row);D3D12_RANGE none={0,0};ID3D12Resource_Unmap(s->readback,0,&none);*written=n;return WG_OK;
}
int32_t wg_gui_close(int64_t handle){Surface*s=NULL;AcquireSRWLockExclusive(&registry);int code=find(handle,&s);if(code==WG_OK){/* Never release an in-flight resource on timeout. Quarantine bounded slot until completion/device removal; no recycle/fallback. */if(!ready_to_release(s))code=WG_DEVICE;else{allocated-=(uint64_t)s->width*s->height;release_surface(s);}}ReleaseSRWLockExclusive(&registry);return code;}
/* Upload is synchronous and immutable. Caller bytes are copied into a
 * private upload resource before any GPU execution. A failing in-flight
 * operation stays quarantined with its reserved pixels until safe close. */
static bool upload_image(Surface*s,Texture*t,uint32_t w,uint32_t h,const uint8_t*p){
 if(s->pending||s->fence_value>=UINT64_MAX-1||!init_textures(s))return false;
 D3D12_RESOURCE_DESC td={0};td.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;td.Width=w;td.Height=h;td.DepthOrArraySize=td.MipLevels=1;td.Format=DXGI_FORMAT_R8G8B8A8_UNORM;td.SampleDesc.Count=1;
 if(!resource(s,D3D12_HEAP_TYPE_DEFAULT,&td,D3D12_RESOURCE_STATE_COPY_DEST,&t->image))return false;
 UINT rows=0;UINT64 row=0,total=0;D3D12_PLACED_SUBRESOURCE_FOOTPRINT footprint={0};
 ID3D12Device_GetCopyableFootprints(s->device,&td,0,1,0,&footprint,&rows,&row,&total);D3D12_SUBRESOURCE_FOOTPRINT fp=footprint.Footprint;
 uint64_t width_bytes=(uint64_t)w*4,pitch=(width_bytes+255)&~255ULL,buffer=pitch*h;
 if(footprint.Offset||fp.Format!=td.Format||fp.Width!=w||fp.Height!=h||fp.Depth!=1||rows!=h||row!=width_bytes||fp.RowPitch!=pitch||total<pitch*(h-1)+width_bytes||total>buffer||buffer>9U*1024U*1024U)return false;
 D3D12_RESOURCE_DESC bd={0};bd.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;bd.Width=buffer;bd.Height=bd.DepthOrArraySize=bd.MipLevels=1;bd.SampleDesc.Count=1;bd.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
 if(!resource(s,D3D12_HEAP_TYPE_UPLOAD,&bd,D3D12_RESOURCE_STATE_GENERIC_READ,&t->upload))return false;
 D3D12_RANGE none={0,0},written={0,(SIZE_T)buffer};void*map=NULL;HRESULT hr=ID3D12Resource_Map(t->upload,0,&none,&map);
 if(FAILED(hr)||!map){if(SUCCEEDED(hr))ID3D12Resource_Unmap(t->upload,0,&none);return false;}
 memset(map,0,(size_t)buffer);for(uint32_t y=0;y<h;y++)memcpy((uint8_t*)map+y*pitch,p+y*width_bytes,(size_t)width_bytes);ID3D12Resource_Unmap(t->upload,0,&written);
 if(FAILED(ID3D12CommandAllocator_Reset(s->allocator))||FAILED(ID3D12GraphicsCommandList_Reset(s->list,s->allocator,NULL)))return false;
 D3D12_TEXTURE_COPY_LOCATION src={0},dst={0};src.pResource=t->upload;src.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;src.PlacedFootprint=footprint;dst.pResource=t->image;dst.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
 ID3D12GraphicsCommandList_CopyTextureRegion(s->list,&dst,0,0,0,&src,NULL);
 D3D12_RESOURCE_BARRIER b={0};b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;b.Transition.pResource=t->image;b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;b.Transition.StateBefore=D3D12_RESOURCE_STATE_COPY_DEST;b.Transition.StateAfter=D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;ID3D12GraphicsCommandList_ResourceBarrier(s->list,1,&b);
 if(!submit_list(s))return false;RELEASE(t->upload);
 D3D12_CPU_DESCRIPTOR_HANDLE handle=ID3D12DescriptorHeap_GetCPUDescriptorHandleForHeapStart(s->srv_heap);if(!handle.ptr)return false;handle.ptr+=(size_t)(t-s->textures)*s->srv_stride;
 ID3D12Device_CreateShaderResourceView(s->device,t->image,NULL,handle);
 return SUCCEEDED(ID3D12Device_GetDeviceRemovedReason(s->device));
}
int32_t wg_gui_texture_upload(int64_t handle,int32_t w,int32_t h,const uint8_t*p,size_t n,int64_t*out){
 if(!out)return WG_INVALID;*out=0;if(w<1||h<1||w>4096||h>4096)return WG_LIMIT;uint64_t pixels=(uint64_t)w*h;if(pixels>MAX_PIXELS)return WG_LIMIT;if(!p||n!=pixels*4)return WG_INVALID;
 Surface*s=NULL;Texture*t=NULL;uint64_t token=0;AcquireSRWLockExclusive(&registry);int code=find(handle,&s);
 if(code==WG_OK){if(s->lost)code=WG_DEVICE;else{for(unsigned i=0;i<MAX_TEXTURES;i++)if(!s->textures[i].pixels){t=&s->textures[i];break;}
  if(!t||serial>=UINT32_MAX||s->texture_pixels+pixels>MAX_TEXTURE_PIXELS_SURFACE||allocated_texture+pixels>MAX_TEXTURE_PIXELS_PROCESS)code=WG_LIMIT;
  else{t->pixels=pixels;s->texture_pixels+=pixels;allocated_texture+=pixels;token=(nonce<<32)|++serial;}}}
 ReleaseSRWLockExclusive(&registry);if(code!=WG_OK)return code;
 if(!upload_image(s,t,(uint32_t)w,(uint32_t)h,p)){
  s->lost=true;s->has_frame=false;AcquireSRWLockExclusive(&registry);if(!s->pending)release_texture(s,t);ReleaseSRWLockExclusive(&registry);return WG_DEVICE;
 }
 t->handle=token;*out=(int64_t)token;return WG_OK;
}
int32_t wg_gui_texture_close(int64_t handle,int64_t texture){if(texture<=0)return WG_STALE;Surface*s=NULL;AcquireSRWLockExclusive(&registry);int code=find(handle,&s);
 if(code==WG_OK){if(s->lost||s->pending)code=WG_DEVICE;else{int i=texture_index(s,(uint64_t)texture);if(i<0)code=WG_STALE;else release_texture(s,&s->textures[i]);}}
 ReleaseSRWLockExclusive(&registry);return code;}
