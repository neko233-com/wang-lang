cbuffer DrawData : register(b0) { float4 p0; float4 p1; float4 tint; float4 viewport; };
 struct VOut { float4 position: SV_POSITION; float4 color: COLOR0; };
 VOut VSMain(uint id:SV_VertexID) { float2 p; if(p1.z>0.5) {
   if(id==0) p=p0.xy; else if(id==1 || id==3) p=float2(p0.z,p0.y); else if(id==2 || id==5) p=float2(p0.x,p0.w); else p=p0.zw;
 } else { p=id==0?p0.xy:(id==1?p0.zw:p1.xy); }
 VOut o; o.position=float4(p.x*2.0/viewport.x-1.0,1.0-p.y*2.0/viewport.y,0,1); o.color=tint; return o; }
 float4 PSMain(VOut input):SV_TARGET { return input.color; }
