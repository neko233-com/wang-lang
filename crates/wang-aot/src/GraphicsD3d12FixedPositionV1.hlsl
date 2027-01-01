// Fixed private WARP diagnostic only. No caller-supplied shader.
cbuffer DrawArguments : register(b0) {
    float4 DimensionsMorph;
    float4 Tint;
};
cbuffer JointPalette : register(b1) {
    float4 PaletteRows[384];
};
struct VertexInput {
    float3 Position : POSITION0;
    float3 Delta : POSITION1;
    float4 Joints : BLENDINDICES0;
    float4 Weights : BLENDWEIGHT0;
};
struct VertexOutput { float4 Position : SV_Position; };
VertexOutput FixedVertex(VertexInput input) {
    // Morph is applied in bind space, before the local affine palette.
    precise float3 localPosition = input.Position + DimensionsMorph.z * input.Delta;
    float4 position = float4(localPosition, 1.0f);
    precise float3 skinned = float3(0,0,0);
    [unroll] for (uint lane = 0; lane < 4; ++lane) {
        uint row = (uint)input.Joints[lane] * 3;
        float3 affine = float3(dot(PaletteRows[row], position),
                               dot(PaletteRows[row+1], position),
                               dot(PaletteRows[row+2], position));
        skinned += input.Weights[lane] * affine;
    }
    VertexOutput output;
    output.Position = float4(2.0f*skinned.x/DimensionsMorph.x-1.0f,
                             1.0f-2.0f*skinned.y/DimensionsMorph.y,0,1);
    return output;
}
float4 FixedPixel() : SV_Target {
    return Tint;
}
