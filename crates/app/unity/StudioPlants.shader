Shader "Terrain Studio/Plants"
{
    Properties { _Leaves("Colour", 2DArray) = "" {} }
    SubShader
    {
        Tags { "RenderPipeline"="UniversalPipeline" "RenderType"="TransparentCutout" "Queue"="AlphaTest" }
        Cull Off
        HLSLINCLUDE
        #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
        #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Lighting.hlsl"
        TEXTURE2D_ARRAY(_Leaves);
        SAMPLER(sampler_Leaves);
        struct Input {
            float4 position : POSITION;
            float3 normal : NORMAL;
            float4 uv : TEXCOORD0;
            half4 color : COLOR;
            UNITY_VERTEX_INPUT_INSTANCE_ID
        };
        struct Output {
            float4 position : SV_POSITION;
            float3 world : TEXCOORD0;
            half3 normal : TEXCOORD1;
            float4 uv : TEXCOORD2;
            half4 color : COLOR;
            half fog : TEXCOORD3;
        };
        Output Vert(Input v) {
            UNITY_SETUP_INSTANCE_ID(v);
            Output o;
            o.world = TransformObjectToWorld(v.position.xyz);
            o.position = TransformWorldToHClip(o.world);
            o.normal = TransformObjectToWorldNormal(v.normal);
            o.uv = v.uv;
            o.color = v.color;
            o.fog = ComputeFogFactor(o.position.z);
            return o;
        }
        half3 SamplePlant(Output i) {
            half4 texel = SAMPLE_TEXTURE2D_ARRAY(_Leaves, sampler_Leaves, i.uv.xy, round(i.uv.z));
            // Thin foliage loses coverage once a pixel spans several leaves.
            // Keep the sharp cutout up close and ease it across distant mips.
            float footprint = max(length(ddx(i.uv.xy)), length(ddy(i.uv.xy))) * 2048.0;
            clip(texel.a - i.uv.w * lerp(1.0, 0.56, smoothstep(2.0, 24.0, footprint)));
            return texel.rgb * 2 * pow(i.color.rgb, 2.2);
        }
        half4 Depth(Output i) : SV_Target {
            SamplePlant(i);
            return 0;
        }
        ENDHLSL
        Pass
        {
            Tags { "LightMode"="UniversalForwardOnly" }
            HLSLPROGRAM
            #pragma target 3.5
            #pragma vertex Vert
            #pragma fragment LitPlant
            #pragma multi_compile_instancing
            #pragma multi_compile_fog
            #pragma multi_compile _ _MAIN_LIGHT_SHADOWS _MAIN_LIGHT_SHADOWS_CASCADE
            #pragma multi_compile_fragment _ _SHADOWS_SOFT
            half4 LitPlant(Output i) : SV_Target {
                half3 albedo = SamplePlant(i);
                Light sun = GetMainLight(TransformWorldToShadowCoord(i.world));
                half3 n = normalize(i.normal);
                half diffuse = dot(n, sun.direction);
                half direct = max(diffuse, -diffuse * i.uv.w);
                half3 light = SampleSH(n) * i.color.a + sun.color * direct * sun.shadowAttenuation;
                return half4(MixFog(albedo * light, i.fog), 1);
            }
            ENDHLSL
        }
        Pass
        {
            Tags { "LightMode"="ShadowCaster" }
            ColorMask 0
            HLSLPROGRAM
            #pragma target 3.5
            #pragma vertex Vert
            #pragma fragment Depth
            #pragma multi_compile_instancing
            ENDHLSL
        }
        Pass
        {
            Tags { "LightMode"="DepthOnly" }
            ColorMask 0
            HLSLPROGRAM
            #pragma target 3.5
            #pragma vertex Vert
            #pragma fragment Depth
            #pragma multi_compile_instancing
            ENDHLSL
        }
    }
}
