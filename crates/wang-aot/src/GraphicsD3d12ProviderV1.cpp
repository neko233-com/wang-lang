/* Private standalone WARP witness only. No Wang selector, signed asset,
 * arbitrary caller shader, public FFI or product runtime dependency. */
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <d3d12.h>
#include <dxgi1_4.h>
#include <bcrypt.h>
#include <wrl/client.h>
#include <array>
#include <climits>
#include <cstring>
#include <memory>
#include <new>
#include <utility>
#include "GraphicsD3d12ProviderV1.h"
extern "C" {
#include "GraphicsPacketV1.h"
}
/* Generated from the exact fixed HLSL by maintainer-only FXC into scratch. */
#include <GraphicsD3d12FixedPositionV1Vs.h>
#include <GraphicsD3d12FixedPositionV1Ps.h>

namespace {
using Microsoft::WRL::ComPtr;
constexpr uint32_t SessionSlots=4;
constexpr size_t MaxRead=size_t(WG3_MAX_PIXELS)*4;
constexpr size_t PaletteStride=size_t(WG3_MAX_JOINTS)*48;
constexpr size_t PaletteCapacity=PaletteStride*WG3_MAX_DRAWS;
static_assert(PaletteStride%256==0);
static_assert(sizeof(float)==4);
static_assert(sizeof(void*)==8,"private x64 diagnostic");

struct Mesh {
    uint64_t handle=0;
    Wg3GeometryInfo info{};
    ComPtr<ID3D12Resource> base,delta,index;
};
struct Session {
    uint64_t handle=0,owner=0,sequence=0,uploads=0,fenceValue=0;
    uint32_t width=0,height=0,pitch=0;
    bool pending=false,signalOk=false,poisoned=false,copySource=false;
    bool software=false,luidMatch=false;
    size_t readbackBytes=0;
    LUID adapterLuid{};
    HANDLE event=nullptr;
    D3D12_CPU_DESCRIPTOR_HANDLE rtv{};
    D3D12_PLACED_SUBRESOURCE_FOOTPRINT footprint{};
    ComPtr<ID3D12Device> device;
    ComPtr<ID3D12CommandQueue> queue;
    ComPtr<ID3D12CommandAllocator> allocator;
    ComPtr<ID3D12GraphicsCommandList> list;
    ComPtr<ID3D12Fence> fence;
    ComPtr<ID3D12RootSignature> root;
    ComPtr<ID3D12PipelineState> pipeline;
    ComPtr<ID3D12DescriptorHeap> heap;
    ComPtr<ID3D12Resource> color,readback,palettes;
    std::array<Mesh,WG3_RESOURCE_SLOTS> meshes{};
    std::unique_ptr<uint8_t[]> frame;
    ~Session(){if(event)CloseHandle(event);}
};
struct Slot {
    Session* session=nullptr;
    uint64_t owner=0;
    bool reserved=false,orphaned=false,reaping=false;
};
SRWLOCK registry=SRWLOCK_INIT;
struct Lock {
    Lock(){AcquireSRWLockExclusive(&registry);}
    ~Lock(){ReleaseSRWLockExclusive(&registry);}
    Lock(const Lock&)=delete;
    Lock& operator=(const Lock&)=delete;
};
std::array<Slot,SessionSlots> slots{};
uint64_t ownerSerial=0,resourceSerial=0;
uint32_t nonce=0,sessionSerial=0;
/* Trivial numeric thread identity never relies on recycled Windows thread ID.
 * Normal exit marks orphaned slots only; no device work under registry. */
struct OwnerToken {
    uint64_t value=0;
    ~OwnerToken(){
        if(!value)return;
        Lock lock;
        for(auto& slot:slots)if(slot.owner==value)slot.orphaned=true;
    }
};
thread_local OwnerToken threadOwner;
thread_local Wg3WarpOpenFailure openFailure{};
uint64_t owner_locked(bool create){
    if(!threadOwner.value&&create&&ownerSerial<INT64_MAX)
        threadOwner.value=++ownerSerial;
    return threadOwner.value;
}
int32_t failed_open(uint32_t stage,HRESULT hr,int32_t status=WG3W_DEVICE){
    openFailure={stage,int32_t(hr)};return status;
}
Session* lookup(int64_t handle,int32_t& status){
    status=WG3W_STALE;if(handle<=0)return nullptr;
    Lock lock;
    for(auto& slot:slots){
        if(!slot.session||slot.orphaned||slot.reaping||
           slot.session->handle!=uint64_t(handle))continue;
        if(!threadOwner.value||slot.owner!=threadOwner.value){
            status=WG3W_OWNER;return nullptr;
        }
        status=WG3W_OK;return slot.session;
    }
    return nullptr;
}
bool terminal(Session& s){
    if(!s.pending)return true;
    if(FAILED(s.device->GetDeviceRemovedReason()))return true;
    if(!s.signalOk)return false;
    const auto value=s.fence->GetCompletedValue();
    if(value==UINT64_MAX)return FAILED(s.device->GetDeviceRemovedReason());
    if(value<s.fenceValue)return false;
    s.pending=false;
    return true;
}
/* Exclusive reaping claim; terminal check and COM destruction outside lock.
 * Uncertain work/reservations stay quarantined, never guessed safe. */
void reap_orphans(){
    for(auto& slot:slots){
        Session* candidate=nullptr;
        {
            Lock lock;
            if(slot.orphaned&&!slot.reserved&&!slot.reaping&&slot.session){
                slot.reaping=true;candidate=slot.session;
            }
        }
        if(!candidate)continue;
        const bool ready=terminal(*candidate);
        Session* remove=nullptr;
        {
            Lock lock;
            if(slot.session==candidate&&slot.orphaned&&slot.reaping){
                if(ready){remove=slot.session;slot=Slot{};}
                else slot.reaping=false;
            }
        }
        delete remove;
    }
}
int reserve(uint64_t& owner,uint64_t& handle){
    Lock lock;
    if(sessionSerial==UINT32_MAX)return -1;
    const uint64_t token=owner_locked(true);if(!token)return -1;
    for(uint32_t index=0;index<SessionSlots;++index){
        auto& slot=slots[index];
        if(slot.session||slot.reserved||slot.orphaned||slot.reaping)continue;
        if(!nonce){
            uint32_t value=0;
            if(BCryptGenRandom(nullptr,reinterpret_cast<PUCHAR>(&value),
                              ULONG(sizeof(value)),BCRYPT_USE_SYSTEM_PREFERRED_RNG)<0)return -1;
            nonce=value&0x7fffffffU;if(!nonce)nonce=1;
        }
        owner=token;handle=(uint64_t(nonce)<<32)|++sessionSerial;
        slot.owner=token;slot.reserved=true;
        return int(index);
    }
    return -1;
}
void publish(int index,Session* session){
    Lock lock;
    auto& slot=slots[size_t(index)];
    if(session){slot.session=session;slot.reserved=false;}
    else slot=Slot{};
}
uint64_t resource_id(size_t index){
    Lock lock;
    if(resourceSerial>=uint64_t(WG3_MAX_GENERATION))return 0;
    return (++resourceSerial)*16u+uint64_t(index)+1u;
}
Mesh* find_mesh(Session& s,uint64_t handle){
    const auto lane=handle%16;
    if(handle<17||handle>uint64_t(WG3_MAX_GENERATION)*16u+WG3_RESOURCE_SLOTS||
       !lane||lane>WG3_RESOURCE_SLOTS)return nullptr;
    auto& mesh=s.meshes[size_t(lane)-1];
    return mesh.handle==handle?&mesh:nullptr;
}
bool same_luid(LUID a,LUID b){return a.LowPart==b.LowPart&&a.HighPart==b.HighPart;}
D3D12_RESOURCE_DESC buffer_desc(size_t count){
    D3D12_RESOURCE_DESC desc{};
    desc.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;desc.Width=count;
    desc.Height=1;desc.DepthOrArraySize=1;desc.MipLevels=1;
    desc.SampleDesc.Count=1;desc.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
    return desc;
}
HRESULT resource(Session& s,D3D12_HEAP_TYPE type,const D3D12_RESOURCE_DESC& desc,
                 D3D12_RESOURCE_STATES state,ComPtr<ID3D12Resource>& out){
    D3D12_HEAP_PROPERTIES heap{};heap.Type=type;heap.CreationNodeMask=heap.VisibleNodeMask=1;
    return s.device->CreateCommittedResource(&heap,D3D12_HEAP_FLAG_NONE,&desc,state,nullptr,
                                              IID_PPV_ARGS(out.ReleaseAndGetAddressOf()));
}
HRESULT buffer(Session& s,D3D12_HEAP_TYPE type,size_t count,
               D3D12_RESOURCE_STATES state,ComPtr<ID3D12Resource>& out){
    const auto desc=buffer_desc(count);return resource(s,type,desc,state,out);
}
bool immutable_upload(Session& s,const uint8_t* bytes,size_t count,ComPtr<ID3D12Resource>& out){
    if(FAILED(buffer(s,D3D12_HEAP_TYPE_UPLOAD,count,D3D12_RESOURCE_STATE_GENERIC_READ,out)))return false;
    void* mapped=nullptr;const D3D12_RANGE noRead{0,0};
    if(FAILED(out->Map(0,&noRead,&mapped)))return false;
    if(!mapped){out->Unmap(0,&noRead);return false;}
    std::memcpy(mapped,bytes,count);const D3D12_RANGE written{0,count};out->Unmap(0,&written);
    return true;
}
HRESULT fixed_pipeline(Session& s){
    D3D12_ROOT_PARAMETER parameters[2]{};
    parameters[0].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
    parameters[0].Constants={0,0,8};
    parameters[0].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
    parameters[1].ParameterType=D3D12_ROOT_PARAMETER_TYPE_CBV;
    parameters[1].Descriptor={1,0};parameters[1].ShaderVisibility=D3D12_SHADER_VISIBILITY_VERTEX;
    D3D12_ROOT_SIGNATURE_DESC signature{};
    signature.NumParameters=2;signature.pParameters=parameters;
    signature.Flags=D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT;
    ComPtr<ID3DBlob> blob,error;
    HRESULT hr=D3D12SerializeRootSignature(&signature,D3D_ROOT_SIGNATURE_VERSION_1,
                                          blob.GetAddressOf(),error.GetAddressOf());
    if(FAILED(hr)||!blob)return FAILED(hr)?hr:E_FAIL;
    hr=s.device->CreateRootSignature(0,blob->GetBufferPointer(),blob->GetBufferSize(),
                                     IID_PPV_ARGS(s.root.GetAddressOf()));
    if(FAILED(hr))return hr;
    const D3D12_INPUT_ELEMENT_DESC inputs[]={
        {"POSITION",0,DXGI_FORMAT_R32G32B32_FLOAT,0,0,D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,0},
        {"BLENDINDICES",0,DXGI_FORMAT_R32G32B32A32_FLOAT,0,40,D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,0},
        {"BLENDWEIGHT",0,DXGI_FORMAT_R32G32B32A32_FLOAT,0,56,D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,0},
        {"POSITION",1,DXGI_FORMAT_R32G32B32_FLOAT,1,0,D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,0}
    };
    D3D12_GRAPHICS_PIPELINE_STATE_DESC ps{};
    ps.pRootSignature=s.root.Get();
    ps.VS={wg3_warp_vs,sizeof(wg3_warp_vs)};
    ps.PS={wg3_warp_ps,sizeof(wg3_warp_ps)};
    ps.InputLayout={inputs,UINT(sizeof(inputs)/sizeof(inputs[0]))};
    auto& blend=ps.BlendState.RenderTarget[0];
    blend.SrcBlend=D3D12_BLEND_ONE;blend.DestBlend=D3D12_BLEND_ZERO;blend.BlendOp=D3D12_BLEND_OP_ADD;
    blend.SrcBlendAlpha=D3D12_BLEND_ONE;blend.DestBlendAlpha=D3D12_BLEND_ZERO;blend.BlendOpAlpha=D3D12_BLEND_OP_ADD;
    blend.LogicOp=D3D12_LOGIC_OP_NOOP;blend.RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
    ps.SampleMask=UINT_MAX;ps.RasterizerState.FillMode=D3D12_FILL_MODE_SOLID;
    ps.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;ps.RasterizerState.DepthClipEnable=TRUE;
    ps.DepthStencilState.DepthFunc=D3D12_COMPARISON_FUNC_ALWAYS;
    ps.DepthStencilState.StencilReadMask=ps.DepthStencilState.StencilWriteMask=0xff;
    ps.DepthStencilState.FrontFace.StencilFailOp=ps.DepthStencilState.FrontFace.StencilDepthFailOp=
        ps.DepthStencilState.FrontFace.StencilPassOp=D3D12_STENCIL_OP_KEEP;
    ps.DepthStencilState.FrontFace.StencilFunc=D3D12_COMPARISON_FUNC_ALWAYS;
    ps.DepthStencilState.BackFace=ps.DepthStencilState.FrontFace;
    ps.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
    ps.NumRenderTargets=1;ps.RTVFormats[0]=DXGI_FORMAT_R8G8B8A8_UNORM;ps.SampleDesc.Count=1;
    return s.device->CreateGraphicsPipelineState(&ps,IID_PPV_ARGS(s.pipeline.GetAddressOf()));
}
int32_t initialize(Session& s){
    ComPtr<IDXGIFactory4> factory;
    HRESULT hr=CreateDXGIFactory2(0,IID_PPV_ARGS(factory.GetAddressOf()));
    if(FAILED(hr))return failed_open(1,hr,WG3W_UNSUPPORTED);
    ComPtr<IDXGIAdapter1> adapter;
    hr=factory->EnumWarpAdapter(IID_PPV_ARGS(adapter.GetAddressOf()));
    if(FAILED(hr)||!adapter)return failed_open(2,FAILED(hr)?hr:E_FAIL,WG3W_UNSUPPORTED);
    DXGI_ADAPTER_DESC1 desc{};hr=adapter->GetDesc1(&desc);
    if(FAILED(hr)||!(desc.Flags&DXGI_ADAPTER_FLAG_SOFTWARE))
        return failed_open(3,FAILED(hr)?hr:E_FAIL,WG3W_UNSUPPORTED);
    s.software=true;s.adapterLuid=desc.AdapterLuid;
    hr=D3D12CreateDevice(adapter.Get(),D3D_FEATURE_LEVEL_11_0,IID_PPV_ARGS(s.device.GetAddressOf()));
    if(FAILED(hr)||!s.device)return failed_open(4,FAILED(hr)?hr:E_FAIL,WG3W_UNSUPPORTED);
    s.luidMatch=same_luid(s.adapterLuid,s.device->GetAdapterLuid());
    if(!s.luidMatch)return failed_open(5,E_FAIL,WG3W_UNSUPPORTED);
    D3D12_COMMAND_QUEUE_DESC q{};q.Type=D3D12_COMMAND_LIST_TYPE_DIRECT;
    hr=s.device->CreateCommandQueue(&q,IID_PPV_ARGS(s.queue.GetAddressOf()));
    if(FAILED(hr))return failed_open(6,hr);
    hr=s.device->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT,IID_PPV_ARGS(s.allocator.GetAddressOf()));
    if(FAILED(hr))return failed_open(7,hr);
    hr=s.device->CreateCommandList(0,D3D12_COMMAND_LIST_TYPE_DIRECT,s.allocator.Get(),nullptr,
                                  IID_PPV_ARGS(s.list.GetAddressOf()));
    if(FAILED(hr))return failed_open(8,hr);
    hr=s.list->Close();if(FAILED(hr))return failed_open(9,hr);
    hr=s.device->CreateFence(0,D3D12_FENCE_FLAG_NONE,IID_PPV_ARGS(s.fence.GetAddressOf()));
    if(FAILED(hr))return failed_open(10,hr);
    s.event=CreateEventW(nullptr,FALSE,FALSE,nullptr);if(!s.event)return failed_open(11,HRESULT_FROM_WIN32(GetLastError()));
    D3D12_RESOURCE_DESC texture{};
    texture.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;texture.Width=s.width;texture.Height=s.height;
    texture.DepthOrArraySize=1;texture.MipLevels=1;texture.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
    texture.SampleDesc.Count=1;texture.Flags=D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
    hr=resource(s,D3D12_HEAP_TYPE_DEFAULT,texture,D3D12_RESOURCE_STATE_RENDER_TARGET,s.color);
    if(FAILED(hr))return failed_open(12,hr);
    UINT rows=0;UINT64 rowBytes=0,total=0;
    s.device->GetCopyableFootprints(&texture,0,1,0,&s.footprint,&rows,&rowBytes,&total);
    const auto& fp=s.footprint.Footprint;
    const uint64_t active=uint64_t(s.width)*4,padded=(active+255)&~uint64_t(255),capacity=padded*s.height;
    if(s.footprint.Offset||fp.Format!=texture.Format||fp.Width!=s.width||fp.Height!=s.height||
       fp.Depth!=1||rows!=s.height||rowBytes!=active||fp.RowPitch!=padded||
       total<padded*(s.height-1)+active||total>capacity||capacity>9u*1024u*1024u)return failed_open(13,E_FAIL);
    s.pitch=fp.RowPitch;s.readbackBytes=size_t(capacity);
    hr=buffer(s,D3D12_HEAP_TYPE_READBACK,s.readbackBytes,D3D12_RESOURCE_STATE_COPY_DEST,s.readback);
    if(FAILED(hr))return failed_open(14,hr);
    hr=buffer(s,D3D12_HEAP_TYPE_UPLOAD,PaletteCapacity,D3D12_RESOURCE_STATE_GENERIC_READ,s.palettes);
    if(FAILED(hr))return failed_open(15,hr);
    D3D12_DESCRIPTOR_HEAP_DESC hd{};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_RTV;hd.NumDescriptors=1;
    hr=s.device->CreateDescriptorHeap(&hd,IID_PPV_ARGS(s.heap.GetAddressOf()));
    if(FAILED(hr))return failed_open(16,hr);
    s.rtv=s.heap->GetCPUDescriptorHandleForHeapStart();if(!s.rtv.ptr)return failed_open(17,E_FAIL);
    s.device->CreateRenderTargetView(s.color.Get(),nullptr,s.rtv);
    hr=fixed_pipeline(s);if(FAILED(hr))return failed_open(18,hr);
    return WG3W_OK;
}
void transition(Session& s,D3D12_RESOURCE_STATES from,D3D12_RESOURCE_STATES to){
    D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    b.Transition.pResource=s.color.Get();b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
    b.Transition.StateBefore=from;b.Transition.StateAfter=to;s.list->ResourceBarrier(1,&b);
}
void rgba(uint32_t packed,float* out){
    for(unsigned i=0;i<4;++i)out[i]=float((packed>>(8*i))&255u)/255.0f;
}
int32_t render(Session& s,const uint8_t* held,const Wg3FrameInfo& f,
               const std::array<Mesh*,WG3_MAX_DRAWS>& meshes){
    const size_t active=size_t(s.width)*4,packedSize=active*s.height;
    std::unique_ptr<uint8_t[]> packed(new(std::nothrow) uint8_t[packedSize]);if(!packed)return WG3W_LIMIT;
    if(s.fenceValue>=UINT64_MAX-1)return WG3W_LIMIT;
    const auto paletteBase=s.palettes->GetGPUVirtualAddress();
    if(!paletteBase||paletteBase%256||paletteBase>UINT64_MAX-PaletteCapacity){s.poisoned=true;return WG3W_DEVICE;}
    for(uint32_t i=0;i<f.draws;++i){
        const Mesh& mesh=*meshes[i];
        if(!mesh.base->GetGPUVirtualAddress()||!mesh.delta->GetGPUVirtualAddress()||
           !mesh.index->GetGPUVirtualAddress()){s.poisoned=true;return WG3W_DEVICE;}
    }
    const D3D12_RANGE noRead{0,0};void* mapped=nullptr;
    if(FAILED(s.palettes->Map(0,&noRead,&mapped))){s.poisoned=true;return WG3W_DEVICE;}
    if(!mapped){s.palettes->Unmap(0,&noRead);s.poisoned=true;return WG3W_DEVICE;}
    const size_t used=PaletteStride*f.draws;std::memset(mapped,0,used);
    for(uint32_t i=0;i<f.draws;++i)
        std::memcpy(static_cast<uint8_t*>(mapped)+PaletteStride*i,held+f.draw[i].palette_offset,f.draw[i].palette_bytes);
    const D3D12_RANGE paletteWritten{0,used};s.palettes->Unmap(0,&paletteWritten);
    if(FAILED(s.allocator->Reset())||FAILED(s.list->Reset(s.allocator.Get(),s.pipeline.Get()))){
        s.poisoned=true;return WG3W_DEVICE;
    }
    if(s.copySource)transition(s,D3D12_RESOURCE_STATE_COPY_SOURCE,D3D12_RESOURCE_STATE_RENDER_TARGET);
    float clear[4];rgba(f.clear_rgba,clear);s.list->ClearRenderTargetView(s.rtv,clear,0,nullptr);
    const D3D12_VIEWPORT viewport{0,0,float(s.width),float(s.height),0,1};
    const D3D12_RECT rect{0,0,LONG(s.width),LONG(s.height)};
    s.list->OMSetRenderTargets(1,&s.rtv,FALSE,nullptr);
    s.list->RSSetViewports(1,&viewport);s.list->RSSetScissorRects(1,&rect);
    s.list->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    s.list->SetGraphicsRootSignature(s.root.Get());
    for(uint32_t i=0;i<f.draws;++i){
        const auto& draw=f.draw[i];const Mesh& mesh=*meshes[i];float morph=0;
        std::memcpy(&morph,&draw.weight_bits,sizeof(morph));
        float args[8]={float(s.width),float(s.height),morph,0,0,0,0,0};rgba(draw.rgba,args+4);
        const D3D12_VERTEX_BUFFER_VIEW vb[]={
            {mesh.base->GetGPUVirtualAddress(),UINT(mesh.info.vertices*80u),80},
            {mesh.delta->GetGPUVirtualAddress(),UINT(mesh.info.vertices*12u),12}
        };
        const D3D12_INDEX_BUFFER_VIEW ib={mesh.index->GetGPUVirtualAddress(),UINT(mesh.info.indices*4u),DXGI_FORMAT_R32_UINT};
        s.list->IASetVertexBuffers(0,2,vb);s.list->IASetIndexBuffer(&ib);
        s.list->SetGraphicsRoot32BitConstants(0,8,args,0);
        s.list->SetGraphicsRootConstantBufferView(1,paletteBase+uint64_t(i)*PaletteStride);
        s.list->DrawIndexedInstanced(mesh.info.indices,1,0,0,0);
    }
    transition(s,D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_COPY_SOURCE);
    D3D12_TEXTURE_COPY_LOCATION source{},dest{};
    source.pResource=s.color.Get();source.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;source.SubresourceIndex=0;
    dest.pResource=s.readback.Get();dest.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;dest.PlacedFootprint=s.footprint;
    s.list->CopyTextureRegion(&dest,0,0,0,&source,nullptr);
    if(FAILED(s.list->Close())){s.poisoned=true;return WG3W_DEVICE;}
    ID3D12CommandList* lists[]={s.list.Get()};
    s.pending=true;s.signalOk=false;++s.fenceValue;s.copySource=true;
    s.queue->ExecuteCommandLists(1,lists);
    if(FAILED(s.queue->Signal(s.fence.Get(),s.fenceValue))){s.poisoned=true;return WG3W_DEVICE;}
    s.signalOk=true;
    if(FAILED(s.fence->SetEventOnCompletion(s.fenceValue,s.event))){s.poisoned=true;return WG3W_DEVICE;}
    const DWORD wait=WaitForSingleObject(s.event,5000);
    if(wait!=WAIT_OBJECT_0){s.poisoned=true;return wait==WAIT_TIMEOUT?WG3W_TIMEOUT:WG3W_DEVICE;}
    const UINT64 completed=s.fence->GetCompletedValue();
    if(completed==UINT64_MAX||completed<s.fenceValue||FAILED(s.device->GetDeviceRemovedReason())){
        s.poisoned=true;return WG3W_DEVICE;
    }
    s.pending=false;
    const D3D12_RANGE readable{0,s.readbackBytes};mapped=nullptr;
    if(FAILED(s.readback->Map(0,&readable,&mapped))){s.poisoned=true;return WG3W_DEVICE;}
    if(!mapped){s.readback->Unmap(0,&noRead);s.poisoned=true;return WG3W_DEVICE;}
    for(uint32_t y=0;y<s.height;++y)
        std::memcpy(packed.get()+active*y,static_cast<const uint8_t*>(mapped)+size_t(s.pitch)*y,active);
    s.readback->Unmap(0,&noRead);
    s.frame=std::move(packed);s.sequence=f.sequence;
    return WG3W_OK;
}
int32_t checked_read(Session& s,int64_t sequence,size_t cap,size_t& length){
    if(s.poisoned||s.pending)return WG3W_DEVICE;
    if(!s.frame)return WG3W_NO_FRAME;
    if(sequence<=0||uint64_t(sequence)!=s.sequence)return WG3W_STALE;
    const size_t bytes=size_t(s.width)*s.height*4u;if(cap<bytes||cap>MaxRead)return WG3W_CAP;
    length=bytes;return WG3W_OK;
}
} // namespace

int32_t wg3_warp_open(int32_t width,int32_t height,int32_t backend,int32_t profile,int64_t* out){
    openFailure={};if(!out)return WG3W_INVALID;*out=0;
    if(backend!=WG3W_EXPLICIT_WARP||profile!=WG3W_FIXED_POSITION)return WG3W_UNSUPPORTED;
    if(width<1||height<1||width>2048||height>2048||uint64_t(width)*uint64_t(height)>WG3_MAX_PIXELS)return WG3W_LIMIT;
    reap_orphans();uint64_t owner=0,handle=0;const int index=reserve(owner,handle);
    if(index<0)return WG3W_LIMIT;
    std::unique_ptr<Session> s(new(std::nothrow) Session);
    if(!s){publish(index,nullptr);return WG3W_LIMIT;}
    s->width=uint32_t(width);s->height=uint32_t(height);s->owner=owner;s->handle=handle;
    const auto status=initialize(*s);
    if(status==WG3W_OK){publish(index,s.release());*out=int64_t(handle);}
    else publish(index,nullptr);
    return status;
}
int32_t wg3_warp_upload(int64_t session,const uint8_t* packet,size_t length,int64_t* out){
    if(!out)return WG3W_INVALID;*out=0;
    if(!packet||length<32||length>WG3_MAX_GEOMETRY)return WG3W_INVALID;
    int32_t status=0;Session* s=lookup(session,status);if(!s)return status;
    if(s->poisoned||s->pending)return WG3W_DEVICE;
    size_t index=0;while(index<s->meshes.size()&&s->meshes[index].handle)++index;
    if(index==s->meshes.size())return WG3W_LIMIT;
    std::unique_ptr<uint8_t[]> held(new(std::nothrow) uint8_t[length]);if(!held)return WG3W_LIMIT;
    std::memcpy(held.get(),packet,length);Mesh mesh{};
    if(wg3_parse_geometry(held.get(),length,&mesh.info)!=WG3_PARSE_OK)return WG3W_INVALID;
    const auto& g=mesh.info;
    if(!immutable_upload(*s,held.get()+g.base_offset,size_t(g.vertices)*80,mesh.base)||
       !immutable_upload(*s,held.get()+g.delta_offset,size_t(g.vertices)*12,mesh.delta)||
       !immutable_upload(*s,held.get()+g.index_offset,size_t(g.indices)*4,mesh.index))return WG3W_DEVICE;
    mesh.handle=resource_id(index);if(!mesh.handle)return WG3W_LIMIT;
    *out=int64_t(mesh.handle);s->meshes[index]=std::move(mesh);++s->uploads;
    return WG3W_OK;
}
int32_t wg3_warp_submit(int64_t session,const uint8_t* packet,size_t length){
    if(!packet||length<48||length>WG3_MAX_FRAME)return WG3W_INVALID;
    int32_t status=0;Session* s=lookup(session,status);if(!s)return status;
    if(s->poisoned||s->pending)return WG3W_DEVICE;
    std::unique_ptr<uint8_t[]> held(new(std::nothrow) uint8_t[length]);if(!held)return WG3W_LIMIT;
    std::memcpy(held.get(),packet,length);Wg3FrameInfo frame{};
    if(wg3_parse_frame(held.get(),length,&frame)!=WG3_PARSE_OK)return WG3W_INVALID;
    if(frame.owner!=s->handle)return WG3W_OWNER;
    if(frame.width!=s->width||frame.height!=s->height)return WG3W_INVALID;
    if(s->sequence==INT64_MAX||frame.sequence!=s->sequence+1)return WG3W_STALE;
    std::array<Mesh*,WG3_MAX_DRAWS> ready{};
    for(uint32_t i=0;i<frame.draws;++i){
        ready[i]=find_mesh(*s,frame.draw[i].handle);if(!ready[i])return WG3W_STALE;
        if(ready[i]->info.joints!=frame.draw[i].joints)return WG3W_INVALID;
    }
    return render(*s,held.get(),frame,ready);
}
int32_t wg3_warp_readback_length(int64_t session,int64_t sequence,size_t cap,size_t* length){
    if(!length)return WG3W_INVALID;*length=0;
    int32_t status=0;Session* s=lookup(session,status);if(!s)return status;
    return checked_read(*s,sequence,cap,*length);
}
int32_t wg3_warp_readback(int64_t session,int64_t sequence,uint8_t* out,size_t cap,size_t* written){
    if(!written)return WG3W_INVALID;*written=0;if(!out)return WG3W_INVALID;
    int32_t status=0;Session* s=lookup(session,status);if(!s)return status;
    size_t length=0;status=checked_read(*s,sequence,cap,length);
    if(status==WG3W_OK){std::memcpy(out,s->frame.get(),length);*written=length;}
    return status;
}
int32_t wg3_warp_retire(int64_t session,int64_t resource){
    int32_t status=0;Session* s=lookup(session,status);if(!s)return status;
    if(s->poisoned||s->pending)return WG3W_DEVICE;
    Mesh* mesh=resource>0?find_mesh(*s,uint64_t(resource)):nullptr;if(!mesh)return WG3W_STALE;
    *mesh=Mesh{};return WG3W_OK;
}
int32_t wg3_warp_close(int64_t session){
    int32_t status=0;Session* s=lookup(session,status);if(!s)return status;
    if(!terminal(*s))return WG3W_BUSY;
    Session* remove=nullptr;
    {
        Lock lock;
        for(auto& slot:slots)if(slot.session==s&&!slot.orphaned&&!slot.reaping){
            remove=slot.session;slot=Slot{};break;
        }
    }
    if(!remove)return WG3W_STALE;
    delete remove;return WG3W_OK;
}
int32_t wg3_warp_witness(int64_t session,Wg3WarpWitness* out){
    if(!out)return WG3W_INVALID;
    int32_t status=0;Session* s=lookup(session,status);if(!s)return status;
    if(s->poisoned||s->pending||!s->frame||!s->sequence)return WG3W_NO_FRAME;
    const uint64_t completed=s->fence->GetCompletedValue();
    if(completed==UINT64_MAX||completed<s->fenceValue||FAILED(s->device->GetDeviceRemovedReason()))return WG3W_DEVICE;
    uint32_t resources=0;for(const auto& mesh:s->meshes)if(mesh.handle)++resources;
    *out={WG3W_EXPLICIT_WARP,uint32_t(s->software),uint32_t(s->luidMatch),1,s->pitch,
          uint32_t(size_t(s->width)*s->height*4u),resources,s->sequence,s->uploads,s->fenceValue};
    return WG3W_OK;
}
Wg3WarpOpenFailure wg3_warp_last_open_failure(void){return openFailure;}
