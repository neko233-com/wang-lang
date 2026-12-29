cbuffer DrawData : register(b0) { float4 p0; float4 p1; float4 uv0; float4 uv1; float4 tint; float4 viewport; };
 Texture2D<float4> image : register(t0);
 struct VOut { float4 position:SV_POSITION; float2 uv:TEXCOORD0; };
 VOut VSMain(uint id:SV_VertexID) {
   float2 p=id==0?p0.xy:(id==1?p0.zw:p1.xy);
   VOut o; o.position=float4(p.x*2.0/viewport.x-1.0,1.0-p.y*2.0/viewport.y,0,1);
   o.uv=id==0?uv0.xy:(id==1?uv0.zw:uv1.xy);return o;
 }
 float4 pm(float4 c){return float4(c.rgb*c.a,c.a);}
 float4 PSMain(VOut input):SV_TARGET {
   uint w,h;image.GetDimensions(w,h);int2 dim=int2(w,h);int2 hi=dim-1;
   float4 c;
   if(uv1.z<0.5){int2 q=int2(floor(input.uv*float2(dim)));c=image.Load(int3(clamp(q,int2(0,0),hi),0));}
   else{float2 p=input.uv*float2(dim)-0.5;int2 q=int2(floor(p));float2 f=frac(p);
   float4 a=pm(image.Load(int3(clamp(q,int2(0,0),hi),0)));float4 b=pm(image.Load(int3(clamp(q+int2(1,0),int2(0,0),hi),0)));
   float4 d=pm(image.Load(int3(clamp(q+int2(0,1),int2(0,0),hi),0)));float4 e=pm(image.Load(int3(clamp(q+int2(1,1),int2(0,0),hi),0)));
   float4 r=lerp(lerp(a,b,f.x),lerp(d,e,f.x),f.y);c=float4(r.a>0?r.rgb/r.a:float3(0,0,0),r.a);}
   return float4(c.rgb*tint.rgb,c.a*tint.a);
 }