/* QuickMD custom highlight.js grammars for languages hljs 11 does not ship:
   TOML, Batch, HLSL, WGSL. Loaded lazily with the highlight.js core and
   registered into the global `hljs`. (CUDA fences are aliased to cpp.) */
(() => {
  if (!window.hljs) return;
  const h = window.hljs;

  h.registerLanguage("toml", (h) => ({
    name: "TOML",
    contains: [
      h.COMMENT("#", "$"),
      { className: "section", begin: "^[ \t]*\\[[^\\]\\n]+\\]" },
      { className: "string", begin: "'''", end: "'''" },
      { className: "string", begin: '"""', end: '"""' },
      { className: "string", begin: "'", end: "'" },
      { className: "string", begin: '"', end: '"', contains: [h.BACKSLASH_ESCAPE] },
      { className: "attr", begin: "^[ \\t]*[A-Za-z0-9_.-]+(?=[ \\t]*=)" },
      h.C_NUMBER_MODE,
      { className: "literal", begin: "\\b(true|false)\\b" },
    ],
  }));

  h.registerLanguage("batch", (h) => ({
    name: "Batch",
    aliases: ["bat", "cmd"],
    case_insensitive: true,
    contains: [
      h.COMMENT("::", "$"),
      h.COMMENT("\\brem\\b", "$", { relevance: 0 }),
      { className: "symbol", begin: "^\\s*:[A-Za-z_][\\w-]*" },
      { className: "variable", begin: "%[A-Za-z_][\\w]*%|![A-Za-z_][\\w]*!" },
      {
        className: "keyword",
        begin:
          "\\b(if|else|goto|call|exit|for|in|do|set|local|echo|not|errorlevel|defined|exist|pause|shift)\\b",
      },
      { className: "operator", begin: "\\b(eq|neq|lss|leq|gtr|geq)\\b" },
      h.QUOTE_STRING_MODE,
      h.C_NUMBER_MODE,
    ],
  }));

  h.registerLanguage("hlsl", (h) => ({
    name: "HLSL",
    keywords: {
      keyword:
        "return if else for while do break continue struct typedef inline uniform static const packoffset cbuffer tbuffer register precision",
      type:
        "void bool bool2 bool3 bool4 fixed fixed2 fixed3 fixed4 half half2 half3 half4 float float2 float3 float4 float2x2 float3x3 float4x4 int int2 int3 int4 uint uint2 uint3 uint4 vector matrix string texture texture1D texture2D texture3D textureCUBE sampler sampler1D sampler2D sampler3D samplerCUBE sampler_state StructuredBuffer ByteAddressBuffer RWTexture RWBuffer",
      built_in:
        "sin cos tan asin acos atan atan2 sinh cosh tanh saturate normalize dot cross mul abs min max floor ceil round trunc frac length distance normalize reflect refract lerp smoothstep step clamp pow exp exp2 log log2 log10 sqrt rsqrt all any asint asfloat ddx ddy f16tof32 f32tof16",
    },
    contains: [h.C_LINE_COMMENT_MODE, h.C_BLOCK_COMMENT_MODE, h.QUOTE_STRING_MODE, h.C_NUMBER_MODE],
  }));

  h.registerLanguage("wgsl", (h) => ({
    name: "WGSL",
    keywords: {
      keyword:
        "fn let var const struct return if else for loop continuing break continue switch case default bitcast select type alias",
      type:
        "f16 f32 i32 u32 bool vec2 vec3 vec4 vec2bool vec3bool vec4bool mat2x2 mat2x3 mat2x4 mat3x2 mat3x3 mat3x4 mat4x2 mat4x3 mat4x4 array ptr texture sampler sampler_comparison function",
      built_in:
        "abs min max clamp mix step smoothstep length distance dot cross normalize faceforward refract reflect pow exp exp2 log log2 sqrt sign floor ceil round fract trunc sin cos tan asin acos atan atan2 sinh cosh tanh degrees radians countTrailingZeros countLeadingZeros firstLeadingBit pack unpack",
    },
    contains: [h.C_LINE_COMMENT_MODE, h.C_BLOCK_COMMENT_MODE, h.QUOTE_STRING_MODE, h.C_NUMBER_MODE],
  }));
})();