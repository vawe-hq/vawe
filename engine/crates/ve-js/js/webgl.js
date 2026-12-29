// WebGL 1 and 2: the script half. The objects, overloads and WebGL-only state live here; every GL call goes to the
// ANGLE context of the canvas (src/webgl.rs). A call or source the engine does not implement reports a page error
// and throws, so a render never draws a WebGL canvas wrong silently.
(() => {
  'use strict';
  const core = Deno.core;
  const ops = core.ops;
  const g = globalThis;
  const hide = (name, value) => Object.defineProperty(g, name, { value, writable: true, configurable: true, enumerable: false });
  const proto = g.HTMLCanvasElement.prototype;
  const previous = proto.getContext;
  const isWebGL = (kind) => /^(experimental-)?webgl2?$/.test(kind);
  const refuse = (what) => {
    const e = new Error(`WebGL: ${what} is not supported by the engine`);
    g.reportError(e);
    throw e;
  };

  if (typeof ops.op_ve_gl_create !== 'function') {
    proto.getContext = function getContext(kind, options) {
      if (isWebGL(kind)) {
        g.reportError(new Error(`getContext('${kind}'): this engine was built without WebGL`));
        return null;
      }
      return previous.call(this, kind, options);
    };
    return;
  }

  // Constants and extensions as Chrome 156 exposes them on macOS (WebGLRenderingContext, WebGL2RenderingContext, getSupportedExtensions).
  const K1 = {DEPTH_BUFFER_BIT:256,STENCIL_BUFFER_BIT:1024,COLOR_BUFFER_BIT:16384,POINTS:0,LINES:1,LINE_LOOP:2,LINE_STRIP:3,TRIANGLES:4,TRIANGLE_STRIP:5,TRIANGLE_FAN:6,ZERO:0,ONE:1,SRC_COLOR:768,ONE_MINUS_SRC_COLOR:769,SRC_ALPHA:770,ONE_MINUS_SRC_ALPHA:771,DST_ALPHA:772,ONE_MINUS_DST_ALPHA:773,DST_COLOR:774,ONE_MINUS_DST_COLOR:775,SRC_ALPHA_SATURATE:776,FUNC_ADD:32774,BLEND_EQUATION:32777,BLEND_EQUATION_RGB:32777,BLEND_EQUATION_ALPHA:34877,FUNC_SUBTRACT:32778,FUNC_REVERSE_SUBTRACT:32779,BLEND_DST_RGB:32968,BLEND_SRC_RGB:32969,BLEND_DST_ALPHA:32970,BLEND_SRC_ALPHA:32971,CONSTANT_COLOR:32769,ONE_MINUS_CONSTANT_COLOR:32770,CONSTANT_ALPHA:32771,ONE_MINUS_CONSTANT_ALPHA:32772,BLEND_COLOR:32773,ARRAY_BUFFER:34962,ELEMENT_ARRAY_BUFFER:34963,ARRAY_BUFFER_BINDING:34964,ELEMENT_ARRAY_BUFFER_BINDING:34965,STREAM_DRAW:35040,STATIC_DRAW:35044,DYNAMIC_DRAW:35048,BUFFER_SIZE:34660,BUFFER_USAGE:34661,CURRENT_VERTEX_ATTRIB:34342,FRONT:1028,BACK:1029,FRONT_AND_BACK:1032,TEXTURE_2D:3553,CULL_FACE:2884,BLEND:3042,DITHER:3024,STENCIL_TEST:2960,DEPTH_TEST:2929,SCISSOR_TEST:3089,POLYGON_OFFSET_FILL:32823,SAMPLE_ALPHA_TO_COVERAGE:32926,SAMPLE_COVERAGE:32928,NO_ERROR:0,INVALID_ENUM:1280,INVALID_VALUE:1281,INVALID_OPERATION:1282,OUT_OF_MEMORY:1285,CW:2304,CCW:2305,LINE_WIDTH:2849,ALIASED_POINT_SIZE_RANGE:33901,ALIASED_LINE_WIDTH_RANGE:33902,CULL_FACE_MODE:2885,FRONT_FACE:2886,DEPTH_RANGE:2928,DEPTH_WRITEMASK:2930,DEPTH_CLEAR_VALUE:2931,DEPTH_FUNC:2932,STENCIL_CLEAR_VALUE:2961,STENCIL_FUNC:2962,STENCIL_FAIL:2964,STENCIL_PASS_DEPTH_FAIL:2965,STENCIL_PASS_DEPTH_PASS:2966,STENCIL_REF:2967,STENCIL_VALUE_MASK:2963,STENCIL_WRITEMASK:2968,STENCIL_BACK_FUNC:34816,STENCIL_BACK_FAIL:34817,STENCIL_BACK_PASS_DEPTH_FAIL:34818,STENCIL_BACK_PASS_DEPTH_PASS:34819,STENCIL_BACK_REF:36003,STENCIL_BACK_VALUE_MASK:36004,STENCIL_BACK_WRITEMASK:36005,VIEWPORT:2978,SCISSOR_BOX:3088,COLOR_CLEAR_VALUE:3106,COLOR_WRITEMASK:3107,UNPACK_ALIGNMENT:3317,PACK_ALIGNMENT:3333,MAX_TEXTURE_SIZE:3379,MAX_VIEWPORT_DIMS:3386,SUBPIXEL_BITS:3408,RED_BITS:3410,GREEN_BITS:3411,BLUE_BITS:3412,ALPHA_BITS:3413,DEPTH_BITS:3414,STENCIL_BITS:3415,POLYGON_OFFSET_UNITS:10752,POLYGON_OFFSET_FACTOR:32824,TEXTURE_BINDING_2D:32873,SAMPLE_BUFFERS:32936,SAMPLES:32937,SAMPLE_COVERAGE_VALUE:32938,SAMPLE_COVERAGE_INVERT:32939,COMPRESSED_TEXTURE_FORMATS:34467,DONT_CARE:4352,FASTEST:4353,NICEST:4354,GENERATE_MIPMAP_HINT:33170,BYTE:5120,UNSIGNED_BYTE:5121,SHORT:5122,UNSIGNED_SHORT:5123,INT:5124,UNSIGNED_INT:5125,FLOAT:5126,DEPTH_COMPONENT:6402,ALPHA:6406,RGB:6407,RGBA:6408,LUMINANCE:6409,LUMINANCE_ALPHA:6410,UNSIGNED_SHORT_4_4_4_4:32819,UNSIGNED_SHORT_5_5_5_1:32820,UNSIGNED_SHORT_5_6_5:33635,FRAGMENT_SHADER:35632,VERTEX_SHADER:35633,MAX_VERTEX_ATTRIBS:34921,MAX_VERTEX_UNIFORM_VECTORS:36347,MAX_VARYING_VECTORS:36348,MAX_COMBINED_TEXTURE_IMAGE_UNITS:35661,MAX_VERTEX_TEXTURE_IMAGE_UNITS:35660,MAX_TEXTURE_IMAGE_UNITS:34930,MAX_FRAGMENT_UNIFORM_VECTORS:36349,SHADER_TYPE:35663,DELETE_STATUS:35712,LINK_STATUS:35714,VALIDATE_STATUS:35715,ATTACHED_SHADERS:35717,ACTIVE_UNIFORMS:35718,ACTIVE_ATTRIBUTES:35721,SHADING_LANGUAGE_VERSION:35724,CURRENT_PROGRAM:35725,NEVER:512,LESS:513,EQUAL:514,LEQUAL:515,GREATER:516,NOTEQUAL:517,GEQUAL:518,ALWAYS:519,KEEP:7680,REPLACE:7681,INCR:7682,DECR:7683,INVERT:5386,INCR_WRAP:34055,DECR_WRAP:34056,VENDOR:7936,RENDERER:7937,VERSION:7938,NEAREST:9728,LINEAR:9729,NEAREST_MIPMAP_NEAREST:9984,LINEAR_MIPMAP_NEAREST:9985,NEAREST_MIPMAP_LINEAR:9986,LINEAR_MIPMAP_LINEAR:9987,TEXTURE_MAG_FILTER:10240,TEXTURE_MIN_FILTER:10241,TEXTURE_WRAP_S:10242,TEXTURE_WRAP_T:10243,TEXTURE:5890,TEXTURE_CUBE_MAP:34067,TEXTURE_BINDING_CUBE_MAP:34068,TEXTURE_CUBE_MAP_POSITIVE_X:34069,TEXTURE_CUBE_MAP_NEGATIVE_X:34070,TEXTURE_CUBE_MAP_POSITIVE_Y:34071,TEXTURE_CUBE_MAP_NEGATIVE_Y:34072,TEXTURE_CUBE_MAP_POSITIVE_Z:34073,TEXTURE_CUBE_MAP_NEGATIVE_Z:34074,MAX_CUBE_MAP_TEXTURE_SIZE:34076,TEXTURE0:33984,TEXTURE1:33985,TEXTURE2:33986,TEXTURE3:33987,TEXTURE4:33988,TEXTURE5:33989,TEXTURE6:33990,TEXTURE7:33991,TEXTURE8:33992,TEXTURE9:33993,TEXTURE10:33994,TEXTURE11:33995,TEXTURE12:33996,TEXTURE13:33997,TEXTURE14:33998,TEXTURE15:33999,TEXTURE16:34000,TEXTURE17:34001,TEXTURE18:34002,TEXTURE19:34003,TEXTURE20:34004,TEXTURE21:34005,TEXTURE22:34006,TEXTURE23:34007,TEXTURE24:34008,TEXTURE25:34009,TEXTURE26:34010,TEXTURE27:34011,TEXTURE28:34012,TEXTURE29:34013,TEXTURE30:34014,TEXTURE31:34015,ACTIVE_TEXTURE:34016,REPEAT:10497,CLAMP_TO_EDGE:33071,MIRRORED_REPEAT:33648,FLOAT_VEC2:35664,FLOAT_VEC3:35665,FLOAT_VEC4:35666,INT_VEC2:35667,INT_VEC3:35668,INT_VEC4:35669,BOOL:35670,BOOL_VEC2:35671,BOOL_VEC3:35672,BOOL_VEC4:35673,FLOAT_MAT2:35674,FLOAT_MAT3:35675,FLOAT_MAT4:35676,SAMPLER_2D:35678,SAMPLER_CUBE:35680,VERTEX_ATTRIB_ARRAY_ENABLED:34338,VERTEX_ATTRIB_ARRAY_SIZE:34339,VERTEX_ATTRIB_ARRAY_STRIDE:34340,VERTEX_ATTRIB_ARRAY_TYPE:34341,VERTEX_ATTRIB_ARRAY_NORMALIZED:34922,VERTEX_ATTRIB_ARRAY_POINTER:34373,VERTEX_ATTRIB_ARRAY_BUFFER_BINDING:34975,IMPLEMENTATION_COLOR_READ_TYPE:35738,IMPLEMENTATION_COLOR_READ_FORMAT:35739,COMPILE_STATUS:35713,LOW_FLOAT:36336,MEDIUM_FLOAT:36337,HIGH_FLOAT:36338,LOW_INT:36339,MEDIUM_INT:36340,HIGH_INT:36341,FRAMEBUFFER:36160,RENDERBUFFER:36161,RGBA4:32854,RGB5_A1:32855,RGB565:36194,DEPTH_COMPONENT16:33189,STENCIL_INDEX8:36168,DEPTH_STENCIL:34041,RENDERBUFFER_WIDTH:36162,RENDERBUFFER_HEIGHT:36163,RENDERBUFFER_INTERNAL_FORMAT:36164,RENDERBUFFER_RED_SIZE:36176,RENDERBUFFER_GREEN_SIZE:36177,RENDERBUFFER_BLUE_SIZE:36178,RENDERBUFFER_ALPHA_SIZE:36179,RENDERBUFFER_DEPTH_SIZE:36180,RENDERBUFFER_STENCIL_SIZE:36181,FRAMEBUFFER_ATTACHMENT_OBJECT_TYPE:36048,FRAMEBUFFER_ATTACHMENT_OBJECT_NAME:36049,FRAMEBUFFER_ATTACHMENT_TEXTURE_LEVEL:36050,FRAMEBUFFER_ATTACHMENT_TEXTURE_CUBE_MAP_FACE:36051,COLOR_ATTACHMENT0:36064,DEPTH_ATTACHMENT:36096,STENCIL_ATTACHMENT:36128,DEPTH_STENCIL_ATTACHMENT:33306,NONE:0,FRAMEBUFFER_COMPLETE:36053,FRAMEBUFFER_INCOMPLETE_ATTACHMENT:36054,FRAMEBUFFER_INCOMPLETE_MISSING_ATTACHMENT:36055,FRAMEBUFFER_INCOMPLETE_DIMENSIONS:36057,FRAMEBUFFER_UNSUPPORTED:36061,FRAMEBUFFER_BINDING:36006,RENDERBUFFER_BINDING:36007,MAX_RENDERBUFFER_SIZE:34024,INVALID_FRAMEBUFFER_OPERATION:1286,UNPACK_FLIP_Y_WEBGL:37440,UNPACK_PREMULTIPLY_ALPHA_WEBGL:37441,CONTEXT_LOST_WEBGL:37442,UNPACK_COLORSPACE_CONVERSION_WEBGL:37443,BROWSER_DEFAULT_WEBGL:37444,RGB8:32849,RGBA8:32856};
  const K2 = {READ_BUFFER:3074,UNPACK_ROW_LENGTH:3314,UNPACK_SKIP_ROWS:3315,UNPACK_SKIP_PIXELS:3316,PACK_ROW_LENGTH:3330,PACK_SKIP_ROWS:3331,PACK_SKIP_PIXELS:3332,COLOR:6144,DEPTH:6145,STENCIL:6146,RED:6403,RGB10_A2:32857,TEXTURE_BINDING_3D:32874,UNPACK_SKIP_IMAGES:32877,UNPACK_IMAGE_HEIGHT:32878,TEXTURE_3D:32879,TEXTURE_WRAP_R:32882,MAX_3D_TEXTURE_SIZE:32883,UNSIGNED_INT_2_10_10_10_REV:33640,MAX_ELEMENTS_VERTICES:33000,MAX_ELEMENTS_INDICES:33001,TEXTURE_MIN_LOD:33082,TEXTURE_MAX_LOD:33083,TEXTURE_BASE_LEVEL:33084,TEXTURE_MAX_LEVEL:33085,MIN:32775,MAX:32776,DEPTH_COMPONENT24:33190,MAX_TEXTURE_LOD_BIAS:34045,TEXTURE_COMPARE_MODE:34892,TEXTURE_COMPARE_FUNC:34893,CURRENT_QUERY:34917,QUERY_RESULT:34918,QUERY_RESULT_AVAILABLE:34919,STREAM_READ:35041,STREAM_COPY:35042,STATIC_READ:35045,STATIC_COPY:35046,DYNAMIC_READ:35049,DYNAMIC_COPY:35050,MAX_DRAW_BUFFERS:34852,DRAW_BUFFER0:34853,DRAW_BUFFER1:34854,DRAW_BUFFER2:34855,DRAW_BUFFER3:34856,DRAW_BUFFER4:34857,DRAW_BUFFER5:34858,DRAW_BUFFER6:34859,DRAW_BUFFER7:34860,DRAW_BUFFER8:34861,DRAW_BUFFER9:34862,DRAW_BUFFER10:34863,DRAW_BUFFER11:34864,DRAW_BUFFER12:34865,DRAW_BUFFER13:34866,DRAW_BUFFER14:34867,DRAW_BUFFER15:34868,MAX_FRAGMENT_UNIFORM_COMPONENTS:35657,MAX_VERTEX_UNIFORM_COMPONENTS:35658,SAMPLER_3D:35679,SAMPLER_2D_SHADOW:35682,FRAGMENT_SHADER_DERIVATIVE_HINT:35723,PIXEL_PACK_BUFFER:35051,PIXEL_UNPACK_BUFFER:35052,PIXEL_PACK_BUFFER_BINDING:35053,PIXEL_UNPACK_BUFFER_BINDING:35055,FLOAT_MAT2x3:35685,FLOAT_MAT2x4:35686,FLOAT_MAT3x2:35687,FLOAT_MAT3x4:35688,FLOAT_MAT4x2:35689,FLOAT_MAT4x3:35690,SRGB:35904,SRGB8:35905,SRGB8_ALPHA8:35907,COMPARE_REF_TO_TEXTURE:34894,RGBA32F:34836,RGB32F:34837,RGBA16F:34842,RGB16F:34843,VERTEX_ATTRIB_ARRAY_INTEGER:35069,MAX_ARRAY_TEXTURE_LAYERS:35071,MIN_PROGRAM_TEXEL_OFFSET:35076,MAX_PROGRAM_TEXEL_OFFSET:35077,MAX_VARYING_COMPONENTS:35659,TEXTURE_2D_ARRAY:35866,TEXTURE_BINDING_2D_ARRAY:35869,R11F_G11F_B10F:35898,UNSIGNED_INT_10F_11F_11F_REV:35899,RGB9_E5:35901,UNSIGNED_INT_5_9_9_9_REV:35902,TRANSFORM_FEEDBACK_BUFFER_MODE:35967,MAX_TRANSFORM_FEEDBACK_SEPARATE_COMPONENTS:35968,TRANSFORM_FEEDBACK_VARYINGS:35971,TRANSFORM_FEEDBACK_BUFFER_START:35972,TRANSFORM_FEEDBACK_BUFFER_SIZE:35973,TRANSFORM_FEEDBACK_PRIMITIVES_WRITTEN:35976,RASTERIZER_DISCARD:35977,MAX_TRANSFORM_FEEDBACK_INTERLEAVED_COMPONENTS:35978,MAX_TRANSFORM_FEEDBACK_SEPARATE_ATTRIBS:35979,INTERLEAVED_ATTRIBS:35980,SEPARATE_ATTRIBS:35981,TRANSFORM_FEEDBACK_BUFFER:35982,TRANSFORM_FEEDBACK_BUFFER_BINDING:35983,RGBA32UI:36208,RGB32UI:36209,RGBA16UI:36214,RGB16UI:36215,RGBA8UI:36220,RGB8UI:36221,RGBA32I:36226,RGB32I:36227,RGBA16I:36232,RGB16I:36233,RGBA8I:36238,RGB8I:36239,RED_INTEGER:36244,RGB_INTEGER:36248,RGBA_INTEGER:36249,SAMPLER_2D_ARRAY:36289,SAMPLER_2D_ARRAY_SHADOW:36292,SAMPLER_CUBE_SHADOW:36293,UNSIGNED_INT_VEC2:36294,UNSIGNED_INT_VEC3:36295,UNSIGNED_INT_VEC4:36296,INT_SAMPLER_2D:36298,INT_SAMPLER_3D:36299,INT_SAMPLER_CUBE:36300,INT_SAMPLER_2D_ARRAY:36303,UNSIGNED_INT_SAMPLER_2D:36306,UNSIGNED_INT_SAMPLER_3D:36307,UNSIGNED_INT_SAMPLER_CUBE:36308,UNSIGNED_INT_SAMPLER_2D_ARRAY:36311,DEPTH_COMPONENT32F:36012,DEPTH32F_STENCIL8:36013,FLOAT_32_UNSIGNED_INT_24_8_REV:36269,FRAMEBUFFER_ATTACHMENT_COLOR_ENCODING:33296,FRAMEBUFFER_ATTACHMENT_COMPONENT_TYPE:33297,FRAMEBUFFER_ATTACHMENT_RED_SIZE:33298,FRAMEBUFFER_ATTACHMENT_GREEN_SIZE:33299,FRAMEBUFFER_ATTACHMENT_BLUE_SIZE:33300,FRAMEBUFFER_ATTACHMENT_ALPHA_SIZE:33301,FRAMEBUFFER_ATTACHMENT_DEPTH_SIZE:33302,FRAMEBUFFER_ATTACHMENT_STENCIL_SIZE:33303,FRAMEBUFFER_DEFAULT:33304,UNSIGNED_INT_24_8:34042,DEPTH24_STENCIL8:35056,UNSIGNED_NORMALIZED:35863,DRAW_FRAMEBUFFER_BINDING:36006,READ_FRAMEBUFFER:36008,DRAW_FRAMEBUFFER:36009,READ_FRAMEBUFFER_BINDING:36010,RENDERBUFFER_SAMPLES:36011,FRAMEBUFFER_ATTACHMENT_TEXTURE_LAYER:36052,MAX_COLOR_ATTACHMENTS:36063,COLOR_ATTACHMENT1:36065,COLOR_ATTACHMENT2:36066,COLOR_ATTACHMENT3:36067,COLOR_ATTACHMENT4:36068,COLOR_ATTACHMENT5:36069,COLOR_ATTACHMENT6:36070,COLOR_ATTACHMENT7:36071,COLOR_ATTACHMENT8:36072,COLOR_ATTACHMENT9:36073,COLOR_ATTACHMENT10:36074,COLOR_ATTACHMENT11:36075,COLOR_ATTACHMENT12:36076,COLOR_ATTACHMENT13:36077,COLOR_ATTACHMENT14:36078,COLOR_ATTACHMENT15:36079,FRAMEBUFFER_INCOMPLETE_MULTISAMPLE:36182,MAX_SAMPLES:36183,HALF_FLOAT:5131,RG:33319,RG_INTEGER:33320,R8:33321,RG8:33323,R16F:33325,R32F:33326,RG16F:33327,RG32F:33328,R8I:33329,R8UI:33330,R16I:33331,R16UI:33332,R32I:33333,R32UI:33334,RG8I:33335,RG8UI:33336,RG16I:33337,RG16UI:33338,RG32I:33339,RG32UI:33340,VERTEX_ARRAY_BINDING:34229,R8_SNORM:36756,RG8_SNORM:36757,RGB8_SNORM:36758,RGBA8_SNORM:36759,SIGNED_NORMALIZED:36764,COPY_READ_BUFFER:36662,COPY_WRITE_BUFFER:36663,COPY_READ_BUFFER_BINDING:36662,COPY_WRITE_BUFFER_BINDING:36663,UNIFORM_BUFFER:35345,UNIFORM_BUFFER_BINDING:35368,UNIFORM_BUFFER_START:35369,UNIFORM_BUFFER_SIZE:35370,MAX_VERTEX_UNIFORM_BLOCKS:35371,MAX_FRAGMENT_UNIFORM_BLOCKS:35373,MAX_COMBINED_UNIFORM_BLOCKS:35374,MAX_UNIFORM_BUFFER_BINDINGS:35375,MAX_UNIFORM_BLOCK_SIZE:35376,MAX_COMBINED_VERTEX_UNIFORM_COMPONENTS:35377,MAX_COMBINED_FRAGMENT_UNIFORM_COMPONENTS:35379,UNIFORM_BUFFER_OFFSET_ALIGNMENT:35380,ACTIVE_UNIFORM_BLOCKS:35382,UNIFORM_TYPE:35383,UNIFORM_SIZE:35384,UNIFORM_BLOCK_INDEX:35386,UNIFORM_OFFSET:35387,UNIFORM_ARRAY_STRIDE:35388,UNIFORM_MATRIX_STRIDE:35389,UNIFORM_IS_ROW_MAJOR:35390,UNIFORM_BLOCK_BINDING:35391,UNIFORM_BLOCK_DATA_SIZE:35392,UNIFORM_BLOCK_ACTIVE_UNIFORMS:35394,UNIFORM_BLOCK_ACTIVE_UNIFORM_INDICES:35395,UNIFORM_BLOCK_REFERENCED_BY_VERTEX_SHADER:35396,UNIFORM_BLOCK_REFERENCED_BY_FRAGMENT_SHADER:35398,INVALID_INDEX:4294967295,MAX_VERTEX_OUTPUT_COMPONENTS:37154,MAX_FRAGMENT_INPUT_COMPONENTS:37157,MAX_SERVER_WAIT_TIMEOUT:37137,OBJECT_TYPE:37138,SYNC_CONDITION:37139,SYNC_STATUS:37140,SYNC_FLAGS:37141,SYNC_FENCE:37142,SYNC_GPU_COMMANDS_COMPLETE:37143,UNSIGNALED:37144,SIGNALED:37145,ALREADY_SIGNALED:37146,TIMEOUT_EXPIRED:37147,CONDITION_SATISFIED:37148,WAIT_FAILED:37149,SYNC_FLUSH_COMMANDS_BIT:1,VERTEX_ATTRIB_ARRAY_DIVISOR:35070,ANY_SAMPLES_PASSED:35887,ANY_SAMPLES_PASSED_CONSERVATIVE:36202,SAMPLER_BINDING:35097,RGB10_A2UI:36975,INT_2_10_10_10_REV:36255,TRANSFORM_FEEDBACK:36386,TRANSFORM_FEEDBACK_PAUSED:36387,TRANSFORM_FEEDBACK_ACTIVE:36388,TRANSFORM_FEEDBACK_BINDING:36389,TEXTURE_IMMUTABLE_FORMAT:37167,MAX_ELEMENT_INDEX:36203,TEXTURE_IMMUTABLE_LEVELS:33503,TIMEOUT_IGNORED:-1,MAX_CLIENT_WAIT_TIMEOUT_WEBGL:37447};
  const EXT1 = ["ANGLE_instanced_arrays","EXT_blend_minmax","EXT_clip_control","EXT_color_buffer_half_float","EXT_depth_clamp","EXT_disjoint_timer_query","EXT_float_blend","EXT_frag_depth","EXT_polygon_offset_clamp","EXT_shader_texture_lod","EXT_texture_compression_bptc","EXT_texture_compression_rgtc","EXT_texture_filter_anisotropic","EXT_texture_mirror_clamp_to_edge","EXT_sRGB","KHR_parallel_shader_compile","OES_element_index_uint","OES_fbo_render_mipmap","OES_standard_derivatives","OES_texture_float","OES_texture_float_linear","OES_texture_half_float","OES_texture_half_float_linear","OES_vertex_array_object","WEBGL_blend_func_extended","WEBGL_color_buffer_float","WEBGL_compressed_texture_astc","WEBGL_compressed_texture_etc","WEBGL_compressed_texture_etc1","WEBGL_compressed_texture_pvrtc","WEBGL_compressed_texture_s3tc","WEBGL_compressed_texture_s3tc_srgb","WEBGL_debug_renderer_info","WEBGL_debug_shaders","WEBGL_depth_texture","WEBGL_draw_buffers","WEBGL_lose_context","WEBGL_multi_draw","WEBGL_polygon_mode"];
  const EXT2 = ["EXT_clip_control","EXT_color_buffer_float","EXT_color_buffer_half_float","EXT_conservative_depth","EXT_depth_clamp","EXT_disjoint_timer_query_webgl2","EXT_float_blend","EXT_polygon_offset_clamp","EXT_render_snorm","EXT_texture_compression_bptc","EXT_texture_compression_rgtc","EXT_texture_filter_anisotropic","EXT_texture_mirror_clamp_to_edge","EXT_texture_norm16","KHR_parallel_shader_compile","NV_shader_noperspective_interpolation","OES_draw_buffers_indexed","OES_sample_variables","OES_shader_multisample_interpolation","OES_texture_float_linear","WEBGL_blend_func_extended","WEBGL_clip_cull_distance","WEBGL_compressed_texture_astc","WEBGL_compressed_texture_etc","WEBGL_compressed_texture_etc1","WEBGL_compressed_texture_pvrtc","WEBGL_compressed_texture_s3tc","WEBGL_compressed_texture_s3tc_srgb","WEBGL_debug_renderer_info","WEBGL_debug_shaders","WEBGL_lose_context","WEBGL_multi_draw","WEBGL_polygon_mode","WEBGL_provoking_vertex","WEBGL_render_shared_exponent","WEBGL_stencil_texturing"];
  const EXT_API = {ANGLE_instanced_arrays:[{VERTEX_ATTRIB_ARRAY_DIVISOR_ANGLE:35070},["drawArraysInstancedANGLE","drawElementsInstancedANGLE","vertexAttribDivisorANGLE"]],
EXT_blend_minmax:[{MIN_EXT:32775,MAX_EXT:32776},[]],
EXT_clip_control:[{LOWER_LEFT_EXT:36001,UPPER_LEFT_EXT:36002,NEGATIVE_ONE_TO_ONE_EXT:37726,ZERO_TO_ONE_EXT:37727,CLIP_ORIGIN_EXT:37724,CLIP_DEPTH_MODE_EXT:37725},["clipControlEXT"]],
EXT_color_buffer_float:[{},[]],
EXT_color_buffer_half_float:[{RGBA16F_EXT:34842,RGB16F_EXT:34843,FRAMEBUFFER_ATTACHMENT_COMPONENT_TYPE_EXT:33297,UNSIGNED_NORMALIZED_EXT:35863},[]],
EXT_conservative_depth:[{},[]],
EXT_depth_clamp:[{DEPTH_CLAMP_EXT:34383},[]],
EXT_disjoint_timer_query:[{QUERY_COUNTER_BITS_EXT:34916,CURRENT_QUERY_EXT:34917,QUERY_RESULT_EXT:34918,QUERY_RESULT_AVAILABLE_EXT:34919,TIME_ELAPSED_EXT:35007,TIMESTAMP_EXT:36392,GPU_DISJOINT_EXT:36795},["beginQueryEXT","createQueryEXT","deleteQueryEXT","endQueryEXT","getQueryEXT","getQueryObjectEXT","isQueryEXT","queryCounterEXT"]],
EXT_disjoint_timer_query_webgl2:[{QUERY_COUNTER_BITS_EXT:34916,TIME_ELAPSED_EXT:35007,TIMESTAMP_EXT:36392,GPU_DISJOINT_EXT:36795},["queryCounterEXT"]],
EXT_float_blend:[{},[]],
EXT_frag_depth:[{},[]],
EXT_polygon_offset_clamp:[{POLYGON_OFFSET_CLAMP_EXT:36379},["polygonOffsetClampEXT"]],
EXT_render_snorm:[{},[]],
EXT_sRGB:[{SRGB_EXT:35904,SRGB_ALPHA_EXT:35906,SRGB8_ALPHA8_EXT:35907,FRAMEBUFFER_ATTACHMENT_COLOR_ENCODING_EXT:33296},[]],
EXT_shader_texture_lod:[{},[]],
EXT_texture_compression_bptc:[{COMPRESSED_RGBA_BPTC_UNORM_EXT:36492,COMPRESSED_SRGB_ALPHA_BPTC_UNORM_EXT:36493,COMPRESSED_RGB_BPTC_SIGNED_FLOAT_EXT:36494,COMPRESSED_RGB_BPTC_UNSIGNED_FLOAT_EXT:36495},[]],
EXT_texture_compression_rgtc:[{COMPRESSED_RED_RGTC1_EXT:36283,COMPRESSED_SIGNED_RED_RGTC1_EXT:36284,COMPRESSED_RED_GREEN_RGTC2_EXT:36285,COMPRESSED_SIGNED_RED_GREEN_RGTC2_EXT:36286},[]],
EXT_texture_filter_anisotropic:[{TEXTURE_MAX_ANISOTROPY_EXT:34046,MAX_TEXTURE_MAX_ANISOTROPY_EXT:34047},[]],
EXT_texture_mirror_clamp_to_edge:[{MIRROR_CLAMP_TO_EDGE_EXT:34627},[]],
EXT_texture_norm16:[{R16_EXT:33322,RG16_EXT:33324,RGB16_EXT:32852,RGBA16_EXT:32859,R16_SNORM_EXT:36760,RG16_SNORM_EXT:36761,RGB16_SNORM_EXT:36762,RGBA16_SNORM_EXT:36763},[]],
KHR_parallel_shader_compile:[{COMPLETION_STATUS_KHR:37297},[]],
NV_shader_noperspective_interpolation:[{},[]],
OES_draw_buffers_indexed:[{},["blendEquationSeparateiOES","blendEquationiOES","blendFuncSeparateiOES","blendFunciOES","colorMaskiOES","disableiOES","enableiOES"]],
OES_element_index_uint:[{},[]],
OES_fbo_render_mipmap:[{},[]],
OES_sample_variables:[{},[]],
OES_shader_multisample_interpolation:[{MIN_FRAGMENT_INTERPOLATION_OFFSET_OES:36443,MAX_FRAGMENT_INTERPOLATION_OFFSET_OES:36444,FRAGMENT_INTERPOLATION_OFFSET_BITS_OES:36445},[]],
OES_standard_derivatives:[{FRAGMENT_SHADER_DERIVATIVE_HINT_OES:35723},[]],
OES_texture_float:[{},[]],
OES_texture_float_linear:[{},[]],
OES_texture_half_float:[{HALF_FLOAT_OES:36193},[]],
OES_texture_half_float_linear:[{},[]],
OES_vertex_array_object:[{VERTEX_ARRAY_BINDING_OES:34229},["bindVertexArrayOES","createVertexArrayOES","deleteVertexArrayOES","isVertexArrayOES"]],
WEBGL_blend_func_extended:[{SRC1_COLOR_WEBGL:35065,SRC1_ALPHA_WEBGL:34185,ONE_MINUS_SRC1_COLOR_WEBGL:35066,ONE_MINUS_SRC1_ALPHA_WEBGL:35067,MAX_DUAL_SOURCE_DRAW_BUFFERS_WEBGL:35068},[]],
WEBGL_clip_cull_distance:[{MAX_CLIP_DISTANCES_WEBGL:3378,MAX_CULL_DISTANCES_WEBGL:33529,MAX_COMBINED_CLIP_AND_CULL_DISTANCES_WEBGL:33530,CLIP_DISTANCE0_WEBGL:12288,CLIP_DISTANCE1_WEBGL:12289,CLIP_DISTANCE2_WEBGL:12290,CLIP_DISTANCE3_WEBGL:12291,CLIP_DISTANCE4_WEBGL:12292,CLIP_DISTANCE5_WEBGL:12293,CLIP_DISTANCE6_WEBGL:12294,CLIP_DISTANCE7_WEBGL:12295},[]],
WEBGL_color_buffer_float:[{RGBA32F_EXT:34836,FRAMEBUFFER_ATTACHMENT_COMPONENT_TYPE_EXT:33297,UNSIGNED_NORMALIZED_EXT:35863},[]],
WEBGL_compressed_texture_astc:[{COMPRESSED_RGBA_ASTC_4x4_KHR:37808,COMPRESSED_RGBA_ASTC_5x4_KHR:37809,COMPRESSED_RGBA_ASTC_5x5_KHR:37810,COMPRESSED_RGBA_ASTC_6x5_KHR:37811,COMPRESSED_RGBA_ASTC_6x6_KHR:37812,COMPRESSED_RGBA_ASTC_8x5_KHR:37813,COMPRESSED_RGBA_ASTC_8x6_KHR:37814,COMPRESSED_RGBA_ASTC_8x8_KHR:37815,COMPRESSED_RGBA_ASTC_10x5_KHR:37816,COMPRESSED_RGBA_ASTC_10x6_KHR:37817,COMPRESSED_RGBA_ASTC_10x8_KHR:37818,COMPRESSED_RGBA_ASTC_10x10_KHR:37819,COMPRESSED_RGBA_ASTC_12x10_KHR:37820,COMPRESSED_RGBA_ASTC_12x12_KHR:37821,COMPRESSED_SRGB8_ALPHA8_ASTC_4x4_KHR:37840,COMPRESSED_SRGB8_ALPHA8_ASTC_5x4_KHR:37841,COMPRESSED_SRGB8_ALPHA8_ASTC_5x5_KHR:37842,COMPRESSED_SRGB8_ALPHA8_ASTC_6x5_KHR:37843,COMPRESSED_SRGB8_ALPHA8_ASTC_6x6_KHR:37844,COMPRESSED_SRGB8_ALPHA8_ASTC_8x5_KHR:37845,COMPRESSED_SRGB8_ALPHA8_ASTC_8x6_KHR:37846,COMPRESSED_SRGB8_ALPHA8_ASTC_8x8_KHR:37847,COMPRESSED_SRGB8_ALPHA8_ASTC_10x5_KHR:37848,COMPRESSED_SRGB8_ALPHA8_ASTC_10x6_KHR:37849,COMPRESSED_SRGB8_ALPHA8_ASTC_10x8_KHR:37850,COMPRESSED_SRGB8_ALPHA8_ASTC_10x10_KHR:37851,COMPRESSED_SRGB8_ALPHA8_ASTC_12x10_KHR:37852,COMPRESSED_SRGB8_ALPHA8_ASTC_12x12_KHR:37853},["getSupportedProfiles"]],
WEBGL_compressed_texture_etc:[{COMPRESSED_R11_EAC:37488,COMPRESSED_SIGNED_R11_EAC:37489,COMPRESSED_RG11_EAC:37490,COMPRESSED_SIGNED_RG11_EAC:37491,COMPRESSED_RGB8_ETC2:37492,COMPRESSED_SRGB8_ETC2:37493,COMPRESSED_RGB8_PUNCHTHROUGH_ALPHA1_ETC2:37494,COMPRESSED_SRGB8_PUNCHTHROUGH_ALPHA1_ETC2:37495,COMPRESSED_RGBA8_ETC2_EAC:37496,COMPRESSED_SRGB8_ALPHA8_ETC2_EAC:37497},[]],
WEBGL_compressed_texture_etc1:[{COMPRESSED_RGB_ETC1_WEBGL:36196},[]],
WEBGL_compressed_texture_pvrtc:[{COMPRESSED_RGB_PVRTC_4BPPV1_IMG:35840,COMPRESSED_RGB_PVRTC_2BPPV1_IMG:35841,COMPRESSED_RGBA_PVRTC_4BPPV1_IMG:35842,COMPRESSED_RGBA_PVRTC_2BPPV1_IMG:35843},[]],
WEBGL_compressed_texture_s3tc:[{COMPRESSED_RGB_S3TC_DXT1_EXT:33776,COMPRESSED_RGBA_S3TC_DXT1_EXT:33777,COMPRESSED_RGBA_S3TC_DXT3_EXT:33778,COMPRESSED_RGBA_S3TC_DXT5_EXT:33779},[]],
WEBGL_compressed_texture_s3tc_srgb:[{COMPRESSED_SRGB_S3TC_DXT1_EXT:35916,COMPRESSED_SRGB_ALPHA_S3TC_DXT1_EXT:35917,COMPRESSED_SRGB_ALPHA_S3TC_DXT3_EXT:35918,COMPRESSED_SRGB_ALPHA_S3TC_DXT5_EXT:35919},[]],
WEBGL_debug_renderer_info:[{UNMASKED_VENDOR_WEBGL:37445,UNMASKED_RENDERER_WEBGL:37446},[]],
WEBGL_debug_shaders:[{},["getTranslatedShaderSource"]],
WEBGL_depth_texture:[{UNSIGNED_INT_24_8_WEBGL:34042},[]],
WEBGL_draw_buffers:[{COLOR_ATTACHMENT0_WEBGL:36064,COLOR_ATTACHMENT1_WEBGL:36065,COLOR_ATTACHMENT2_WEBGL:36066,COLOR_ATTACHMENT3_WEBGL:36067,COLOR_ATTACHMENT4_WEBGL:36068,COLOR_ATTACHMENT5_WEBGL:36069,COLOR_ATTACHMENT6_WEBGL:36070,COLOR_ATTACHMENT7_WEBGL:36071,COLOR_ATTACHMENT8_WEBGL:36072,COLOR_ATTACHMENT9_WEBGL:36073,COLOR_ATTACHMENT10_WEBGL:36074,COLOR_ATTACHMENT11_WEBGL:36075,COLOR_ATTACHMENT12_WEBGL:36076,COLOR_ATTACHMENT13_WEBGL:36077,COLOR_ATTACHMENT14_WEBGL:36078,COLOR_ATTACHMENT15_WEBGL:36079,DRAW_BUFFER0_WEBGL:34853,DRAW_BUFFER1_WEBGL:34854,DRAW_BUFFER2_WEBGL:34855,DRAW_BUFFER3_WEBGL:34856,DRAW_BUFFER4_WEBGL:34857,DRAW_BUFFER5_WEBGL:34858,DRAW_BUFFER6_WEBGL:34859,DRAW_BUFFER7_WEBGL:34860,DRAW_BUFFER8_WEBGL:34861,DRAW_BUFFER9_WEBGL:34862,DRAW_BUFFER10_WEBGL:34863,DRAW_BUFFER11_WEBGL:34864,DRAW_BUFFER12_WEBGL:34865,DRAW_BUFFER13_WEBGL:34866,DRAW_BUFFER14_WEBGL:34867,DRAW_BUFFER15_WEBGL:34868,MAX_COLOR_ATTACHMENTS_WEBGL:36063,MAX_DRAW_BUFFERS_WEBGL:34852},["drawBuffersWEBGL"]],
WEBGL_lose_context:[{},["loseContext","restoreContext"]],
WEBGL_multi_draw:[{},["multiDrawArraysInstancedWEBGL","multiDrawArraysWEBGL","multiDrawElementsInstancedWEBGL","multiDrawElementsWEBGL"]],
WEBGL_polygon_mode:[{POLYGON_MODE_WEBGL:2880,POLYGON_OFFSET_LINE_WEBGL:10754,LINE_WEBGL:6913,FILL_WEBGL:6914},["polygonModeWEBGL"]],
WEBGL_provoking_vertex:[{FIRST_VERTEX_CONVENTION_WEBGL:36429,LAST_VERTEX_CONVENTION_WEBGL:36430,PROVOKING_VERTEX_WEBGL:36431},["provokingVertexWEBGL"]],
WEBGL_render_shared_exponent:[{},[]],
WEBGL_stencil_texturing:[{DEPTH_STENCIL_TEXTURE_MODE_WEBGL:37098,STENCIL_INDEX_WEBGL:6401},[]]};
  const [SCALAR, DATA] = ops.op_ve_gl_names();
  const S = Object.fromEntries(SCALAR.map((n, i) => [n, i]));
  const D = Object.fromEntries(DATA.map((n, i) => [n, i]));
  const EMPTY = new Uint8Array(0);
  const n = (v) => (typeof v === 'number' ? v : +v || 0);
  const K = { ...K1, ...K2 };

  class WebGLObject {
    constructor(gl, id) { this._gl = gl; this._id = id; this._deleted = false; }
  }
  class WebGLBuffer extends WebGLObject {}
  class WebGLTexture extends WebGLObject {}
  class WebGLFramebuffer extends WebGLObject {}
  class WebGLRenderbuffer extends WebGLObject {}
  class WebGLProgram extends WebGLObject {}
  class WebGLShader extends WebGLObject {}
  class WebGLVertexArrayObject extends WebGLObject {}
  class WebGLVertexArrayObjectOES extends WebGLObject {}
  class WebGLSampler extends WebGLObject {}
  class WebGLSync extends WebGLObject {}
  class WebGLQuery extends WebGLObject {}
  class WebGLTransformFeedback extends WebGLObject {}
  class WebGLUniformLocation {
    constructor(program, loc) { this._p = program; this._loc = loc; }
  }
  class WebGLActiveInfo {
    constructor(size, type, name) { this.size = size; this.type = type; this.name = name; }
  }
  class WebGLShaderPrecisionFormat {
    constructor(r) { this.rangeMin = r[0]; this.rangeMax = r[1]; this.precision = r[2]; }
  }
  class WebGLContextEvent extends (g.Event || Object) {}
  for (const c of [WebGLObject, WebGLBuffer, WebGLTexture, WebGLFramebuffer, WebGLRenderbuffer, WebGLProgram, WebGLShader, WebGLVertexArrayObject, WebGLVertexArrayObjectOES,
    WebGLSampler, WebGLSync, WebGLQuery, WebGLTransformFeedback, WebGLUniformLocation, WebGLActiveInfo, WebGLShaderPrecisionFormat, WebGLContextEvent]) hide(c.name, c);

  // Object kinds of op_ve_gl_object.
  const KIND = { buffer: 0, texture: 1, framebuffer: 2, renderbuffer: 3, vertexArray: 4, sampler: 5, vertexArrayOES: 6 };
  const BINDING_KIND = {
    0x8894: 'buffer', 0x8895: 'buffer', 0x8F36: 'buffer', 0x8F37: 'buffer', 0x88ED: 'buffer', 0x88EF: 'buffer', 0x8A28: 'buffer', 0x8C8F: 'buffer',
    0x8B8D: 'program', 0x8CA6: 'framebuffer', 0x8CAA: 'framebuffer', 0x8CA7: 'renderbuffer', 0x8069: 'texture', 0x8514: 'texture', 0x806A: 'texture',
    0x8C1D: 'texture', 0x85B5: 'vertexArray', 0x8919: 'sampler',
  };
  const BOOL_STATE = new Set([0x0BE2, 0x0B44, 0x0B71, 0x0B72, 0x0BD0, 0x8037, 0x809E, 0x80A0, 0x80AB, 0x0C11, 0x0B90, 0x8C89, 0x8E24, 0x8E23]);
  const FLOAT_STATE = new Set([0x0B73, 0x0B21, 0x8038, 0x2A00, 0x80AA, 0x84FD, 0x84FF]);
  const FLOAT_ARRAY = { 0x846E: 2, 0x846D: 2, 0x0B70: 2, 0x8005: 4, 0x0C22: 4 };
  const INT_ARRAY = { 0x0D3A: 2, 0x0C10: 4, 0x0BA2: 4 };
  const UNSIGNED_STATE = new Set([0x0B98, 0x8CA5, 0x0B93, 0x8CA4]);
  const DRAW_BUFFER0 = 0x8825;
  const BACK = 0x0405;

  const bytesPerType = (type) => ({ 0x1400: 1, 0x1401: 1, 0x1402: 2, 0x1403: 2, 0x1404: 4, 0x1405: 4, 0x1406: 4, 0x140B: 2, 0x8D61: 2,
    0x8033: 2, 0x8034: 2, 0x8363: 2, 0x8368: 4, 0x8C3B: 4, 0x8C3E: 4, 0x84FA: 4, 0x8DAD: 8 }[type] || 0);
  const PACKED = new Set([0x8033, 0x8034, 0x8363, 0x8368, 0x8C3B, 0x8C3E, 0x84FA, 0x8DAD]);
  const components = (format) => ({ 0x1906: 1, 0x1909: 1, 0x190A: 2, 0x1907: 3, 0x1908: 4, 0x1903: 1, 0x8227: 2, 0x8D94: 1, 0x8228: 2, 0x8D98: 3,
    0x8D99: 4, 0x1902: 1, 0x84F9: 1, 0x8C40: 3, 0x8C42: 4 }[format] || 0);
  const pixelBytes = (format, type) => (PACKED.has(type) ? bytesPerType(type) : components(format) * bytesPerType(type));

  // Bytes a pixel transfer of w x h x d touches under the pack or unpack state `st` (alignment, row length, skips).
  const transferBytes = (st, alignKey, w, h, d, format, type, rowKey, skipPx, skipRows, imgHeightKey, skipImages) => {
    const bpp = pixelBytes(format, type);
    if (!bpp) return -1;
    if (!w || !h || !d) return 0;
    const align = st[alignKey];
    const rowPixels = st[rowKey] || w;
    const rowBytes = Math.ceil((rowPixels * bpp) / align) * align;
    const imageRows = (imgHeightKey && st[imgHeightKey]) || h;
    const images = (skipImages ? st[skipImages] : 0) + d - 1;
    return images * imageRows * rowBytes + (st[skipRows] + h - 1) * rowBytes + (st[skipPx] + w) * bpp;
  };

  const viewBytes = (view, srcOffset = 0, length = 0) => {
    if (view instanceof ArrayBuffer) return new Uint8Array(view);
    if (!ArrayBuffer.isView(view)) return null;
    const size = view.BYTES_PER_ELEMENT || 1;
    const count = length || (view.byteLength / size - srcOffset);
    if (srcOffset * size + count * size > view.byteLength || count < 0) return undefined;
    return new Uint8Array(view.buffer, view.byteOffset + srcOffset * size, count * size);
  };

  const live = [];

  class WebGLBase {
    constructor(canvas, version, attrs) {
      this._canvas = canvas;
      this._v = version;
      this._attrs = attrs;
      const flags = (attrs.alpha ? 1 : 0) | (attrs.depth ? 2 : 0) | (attrs.stencil ? 4 : 0) | (attrs.antialias ? 8 : 0) | (attrs.premultipliedAlpha ? 16 : 0) | (attrs.preserveDrawingBuffer ? 32 : 0);
      this._w = canvas.width;
      this._h = canvas.height;
      this._c = ops.op_ve_gl_create(canvas._id ?? 0xffffffff, this._w, this._h, version, flags);
      this._fb0 = ops.op_ve_gl_default_fb(this._c);
      this._err = [];
      this._drawFb = null;
      this._readFb = null;
      this._program = null;
      this._flipY = false;
      this._premultiply = false;
      this._colorspace = 0x9244;
      this._unpack = { 0x0CF5: 4, 0x0CF2: 0, 0x0CF4: 0, 0x0CF3: 0, 0x806E: 0, 0x806D: 0 };
      this._pack = { 0x0D05: 4, 0x0D02: 0, 0x0D04: 0, 0x0D03: 0 };
      this._exts = new Map();
      this._objs = new Map();
      this._sources = new Map();
      this._dirty = true;
      live.push(this);
    }

    _s(name, a0, a1, a2, a3, a4, a5, a6, a7, a8, a9) {
      return ops.op_ve_gl(this._c, S[name], n(a0), n(a1), n(a2), n(a3), n(a4), n(a5), n(a6), n(a7), n(a8), n(a9));
    }
    _d(name, args, bytes, offset) {
      const a = args;
      const isNull = bytes === null;
      return ops.op_ve_gl_data(this._c, D[name], n(a[0]), n(a[1]), n(a[2]), n(a[3]), n(a[4]), n(a[5]), n(a[6]), n(a[7]), n(a[8]), n(a[9]), isNull ? EMPTY : bytes, isNull, n(offset));
    }
    _error(code) { this._err.push(code); }
    _id(o) { return o ? o._id : 0; }
    _own(o) { if (o) this._objs.set(`${o.constructor.name}:${o._id}`, o); return o; }
    _lookup(cls, id) { return id ? this._objs.get(`${cls}:${id}`) ?? null : null; }
    _touch() {
      if (this._drawFb !== null) return;
      if (this._unread) { this._unread = false; ops.op_ve_gl_present(this._c, false); }
      this._dirty = true;
    }
    _resize() {
      const c = this._canvas;
      if (c.width === this._w && c.height === this._h) return;
      this._w = c.width;
      this._h = c.height;
      ops.op_ve_gl_resize(this._c, this._w, this._h);
      this._dirty = true;
    }
    // `seen` false: nobody looks at this frame, so it stays in the drawing buffer until a later read or the next draw.
    _present(seen) {
      this._resize();
      if (!this._dirty) return;
      this._unread = !seen;
      if (!seen) return;
      this._dirty = false;
      ops.op_ve_gl_present(this._c, true);
    }
    _snapshot() {
      if (this._unread) this._present(true);
      this._resize();
      return ops.op_ve_gl_snapshot(this._c);
    }

    get canvas() { return this._canvas; }
    get drawingBufferWidth() { return Math.max(1, this._canvas.width); }
    get drawingBufferHeight() { return Math.max(1, this._canvas.height); }
    get drawingBufferColorSpace() { return 'srgb'; }
    set drawingBufferColorSpace(v) { if (v !== 'srgb') refuse(`drawingBufferColorSpace '${v}'`); }
    get unpackColorSpace() { return 'srgb'; }
    set unpackColorSpace(v) { if (v !== 'srgb') refuse(`unpackColorSpace '${v}'`); }
    getContextAttributes() { return { ...this._attrs }; }
    isContextLost() { return false; }
    makeXRCompatible() { return refuse('makeXRCompatible'); }
    getError() {
      if (this._err.length) return this._err.shift();
      return this._s('GetError');
    }

    // ---- objects
    createBuffer() { return this._own(new WebGLBuffer(this, ops.op_ve_gl_object(this._c, KIND.buffer, 0))); }
    createTexture() { return this._own(new WebGLTexture(this, ops.op_ve_gl_object(this._c, KIND.texture, 0))); }
    createFramebuffer() { return this._own(new WebGLFramebuffer(this, ops.op_ve_gl_object(this._c, KIND.framebuffer, 0))); }
    createRenderbuffer() { return this._own(new WebGLRenderbuffer(this, ops.op_ve_gl_object(this._c, KIND.renderbuffer, 0))); }
    createProgram() { return this._own(new WebGLProgram(this, this._s('CreateProgram'))); }
    createShader(type) {
      const id = this._s('CreateShader', type);
      if (!id) return null;
      const s = this._own(new WebGLShader(this, id));
      s._source = '';
      return s;
    }
    _delete(o, kind) {
      if (!o || o._deleted) return;
      o._deleted = true;
      ops.op_ve_gl_object(this._c, kind, o._id);
      this._objs.delete(`${o.constructor.name}:${o._id}`);
    }
    deleteBuffer(o) { this._delete(o, KIND.buffer); }
    deleteTexture(o) { this._delete(o, KIND.texture); }
    deleteRenderbuffer(o) { this._delete(o, KIND.renderbuffer); }
    deleteFramebuffer(o) {
      if (!o || o._deleted) return;
      const draw = this._drawFb === o;
      const read = this._readFb === o;
      this._delete(o, KIND.framebuffer);
      if (draw) { this._drawFb = null; this._s('BindFramebuffer', this._v === 2 ? 0x8CA9 : 0x8D40, this._fb0); }
      if (read) { this._readFb = null; this._s('BindFramebuffer', this._v === 2 ? 0x8CA8 : 0x8D40, this._fb0); }
    }
    deleteProgram(o) {
      if (!o || o._deleted) return;
      o._deleted = true;
      this._s('DeleteProgram', o._id);
    }
    deleteShader(o) {
      if (!o || o._deleted) return;
      o._deleted = true;
      this._s('DeleteShader', o._id);
    }
    isBuffer(o) { return !!o && !o._deleted && o instanceof WebGLBuffer; }
    isTexture(o) { return !!o && !o._deleted && o instanceof WebGLTexture; }
    isFramebuffer(o) { return !!o && !o._deleted && o instanceof WebGLFramebuffer; }
    isRenderbuffer(o) { return !!o && !o._deleted && o instanceof WebGLRenderbuffer; }
    isProgram(o) { return !!o && !o._deleted && o instanceof WebGLProgram; }
    isShader(o) { return !!o && !o._deleted && o instanceof WebGLShader; }

    // ---- bindings
    bindBuffer(target, b) { this._s('BindBuffer', target, this._id(b)); }
    bindTexture(target, t) { this._s('BindTexture', target, this._id(t)); }
    bindRenderbuffer(target, r) { this._s('BindRenderbuffer', target, this._id(r)); }
    bindFramebuffer(target, f) {
      this._s('BindFramebuffer', target, f ? f._id : this._fb0);
      if (target === 0x8D40 || target === 0x8CA9) this._drawFb = f || null;
      if (target === 0x8D40 || target === 0x8CA8) this._readFb = f || null;
    }
    useProgram(p) { this._program = p || null; this._s('UseProgram', this._id(p)); }
    activeTexture(t) { this._s('ActiveTexture', t); }

    // ---- state
    enable(cap) { this._s('Enable', cap); }
    disable(cap) { this._s('Disable', cap); }
    isEnabled(cap) { return !!this._s('IsEnabled', cap); }
    blendColor(r, gg, b, a) { this._s('BlendColor', r, gg, b, a); }
    blendEquation(m) { this._s('BlendEquation', m); }
    blendEquationSeparate(a, b) { this._s('BlendEquationSeparate', a, b); }
    blendFunc(a, b) { this._s('BlendFunc', a, b); }
    blendFuncSeparate(a, b, c, d) { this._s('BlendFuncSeparate', a, b, c, d); }
    clearColor(r, gg, b, a) { this._s('ClearColor', r, gg, b, a); }
    clearDepth(d) { this._s('ClearDepthf', d); }
    clearStencil(s) { this._s('ClearStencil', s); }
    colorMask(r, gg, b, a) { this._s('ColorMask', !!r, !!gg, !!b, !!a); }
    cullFace(m) { this._s('CullFace', m); }
    depthFunc(f) { this._s('DepthFunc', f); }
    depthMask(f) { this._s('DepthMask', !!f); }
    depthRange(a, b) { this._s('DepthRangef', a, b); }
    frontFace(m) { this._s('FrontFace', m); }
    hint(t, m) { this._s('Hint', t, m); }
    lineWidth(w) { this._s('LineWidth', w); }
    polygonOffset(f, u) { this._s('PolygonOffset', f, u); }
    sampleCoverage(v, inv) { this._s('SampleCoverage', v, !!inv); }
    scissor(x, y, w, h) { this._s('Scissor', x, y, w, h); }
    viewport(x, y, w, h) { this._s('Viewport', x, y, w, h); }
    stencilFunc(f, r, m) { this._s('StencilFunc', f, r, m >>> 0); }
    stencilFuncSeparate(face, f, r, m) { this._s('StencilFuncSeparate', face, f, r, m >>> 0); }
    stencilMask(m) { this._s('StencilMask', m >>> 0); }
    stencilMaskSeparate(face, m) { this._s('StencilMaskSeparate', face, m >>> 0); }
    stencilOp(a, b, c) { this._s('StencilOp', a, b, c); }
    stencilOpSeparate(face, a, b, c) { this._s('StencilOpSeparate', face, a, b, c); }
    pixelStorei(pname, param) {
      if (pname === 0x9240) this._flipY = !!param;
      else if (pname === 0x9241) this._premultiply = !!param;
      else if (pname === 0x9243) this._colorspace = param;
      else {
        if (pname in this._unpack) this._unpack[pname] = n(param);
        if (pname in this._pack) this._pack[pname] = n(param);
        this._s('PixelStorei', pname, param);
      }
    }
    finish() { this._s('Finish'); }
    flush() { this._s('Flush'); }

    // ---- drawing
    clear(mask) { this._touch(); this._s('Clear', mask); }
    drawArrays(mode, first, count) { this._touch(); this._s('DrawArrays', mode, first, count); }
    drawElements(mode, count, type, offset) { this._touch(); this._s('DrawElements', mode, count, type, offset); }

    // ---- buffers
    bufferData(target, data, usage, srcOffset = 0, length = 0) {
      if (typeof data === 'number') return void this._d('BufferData', [target, data, usage], null, 0);
      if (data === null || data === undefined) return this._error(0x0501);
      const bytes = viewBytes(data, srcOffset, length);
      if (!bytes) return this._error(bytes === undefined ? 0x0501 : 0x0500);
      this._d('BufferData', [target, bytes.byteLength, usage], bytes);
    }
    bufferSubData(target, offset, data, srcOffset = 0, length = 0) {
      const bytes = viewBytes(data, srcOffset, length);
      if (!bytes) return this._error(bytes === undefined ? 0x0501 : 0x0500);
      this._d('BufferSubData', [target, offset, bytes.byteLength], bytes);
    }
    getBufferParameter(target, pname) { return ops.op_ve_gl_param(this._c, 2, target, pname, 0)[0]; }

    // ---- shaders and programs
    shaderSource(s, source) { s._source = String(source); ops.op_ve_gl_shader_source(this._c, s._id, s._source); }
    getShaderSource(s) { return s ? s._source : null; }
    compileShader(s) { this._s('CompileShader', s._id); }
    attachShader(p, s) { this._s('AttachShader', p._id, s._id); }
    detachShader(p, s) { this._s('DetachShader', p._id, s._id); }
    linkProgram(p) { this._s('LinkProgram', p._id); }
    validateProgram(p) { this._s('ValidateProgram', p._id); }
    getShaderParameter(s, pname) {
      const v = ops.op_ve_gl_param(this._c, 0, s._id, pname, 0)[0];
      return pname === 0x8B4F ? v : !!v;
    }
    getProgramParameter(p, pname) {
      if (pname === 0x91B1) return true;
      const v = ops.op_ve_gl_param(this._c, 1, p._id, pname, 0)[0];
      return [0x8B80, 0x8B82, 0x8B83].includes(pname) ? !!v : v;
    }
    getShaderInfoLog(s) { return ops.op_ve_gl_info_log(this._c, s._id, false); }
    getProgramInfoLog(p) { return ops.op_ve_gl_info_log(this._c, p._id, true); }
    getShaderPrecisionFormat(shader, precision) { return new WebGLShaderPrecisionFormat(ops.op_ve_gl_param(this._c, 11, shader, precision, 0)); }
    getAttachedShaders(p) { return refuse('getAttachedShaders'); }
    getAttribLocation(p, name) { return ops.op_ve_gl_named(this._c, 0, p._id, 0, String(name)); }
    bindAttribLocation(p, index, name) { ops.op_ve_gl_named(this._c, 2, p._id, index, String(name)); }
    getUniformLocation(p, name) {
      const loc = ops.op_ve_gl_named(this._c, 1, p._id, 0, String(name));
      return loc < 0 ? null : new WebGLUniformLocation(p, loc);
    }
    getActiveAttrib(p, i) { const r = ops.op_ve_gl_active(this._c, p._id, i, false); return r ? new WebGLActiveInfo(...r) : null; }
    getActiveUniform(p, i) { const r = ops.op_ve_gl_active(this._c, p._id, i, true); return r ? new WebGLActiveInfo(...r) : null; }
    getUniform() { return refuse('getUniform'); }

    // ---- uniforms
    _loc(loc) {
      if (loc === null || loc === undefined) return null;
      if (loc._p !== this._program) { this._error(0x0502); return null; }
      return loc._loc;
    }
    _uv(name, loc, data, srcOffset, srcLength, Kind, comps, transpose) {
      const l = this._loc(loc);
      if (l === null) return;
      let v = data instanceof Kind ? data : Kind.from(data);
      if (srcOffset || srcLength) v = v.subarray(srcOffset, srcLength ? srcOffset + srcLength : undefined);
      if (!v.length || v.length % comps) return this._error(0x0501);
      const bytes = new Uint8Array(v.buffer, v.byteOffset, v.byteLength);
      if (transpose === undefined) this._d(name, [l, v.length / comps], bytes);
      else this._d(name, [l, v.length / comps, transpose], bytes);
    }

    // ---- vertex attributes
    enableVertexAttribArray(i) { this._s('EnableVertexAttribArray', i); }
    disableVertexAttribArray(i) { this._s('DisableVertexAttribArray', i); }
    vertexAttribPointer(i, size, type, normalized, stride, offset) { this._s('VertexAttribPointer', i, size, type, !!normalized, stride, offset); }
    vertexAttrib1f(i, x) { this._s('VertexAttrib1f', i, x); }
    vertexAttrib2f(i, x, y) { this._s('VertexAttrib2f', i, x, y); }
    vertexAttrib3f(i, x, y, z) { this._s('VertexAttrib3f', i, x, y, z); }
    vertexAttrib4f(i, x, y, z, w) { this._s('VertexAttrib4f', i, x, y, z, w); }
    getVertexAttrib(i, pname) {
      if (pname === 0x8626) return new Float32Array(ops.op_ve_gl_param(this._c, 8, i, pname, 0).slice(0, 4));
      const v = ops.op_ve_gl_param(this._c, 7, i, pname, 0)[0];
      if (pname === 0x889F) return this._lookup('WebGLBuffer', v);
      return [0x8622, 0x886A, 0x88FD].includes(pname) ? !!v : v;
    }
    getVertexAttribOffset() { return refuse('getVertexAttribOffset'); }

    // ---- textures
    texParameteri(t, p, v) { this._s('TexParameteri', t, p, v); }
    texParameterf(t, p, v) { this._s('TexParameterf', t, p, v); }
    getTexParameter(t, pname) {
      if ([0x84FE, 0x813A, 0x813B].includes(pname)) return ops.op_ve_gl_param(this._c, 5, t, pname, 0)[0];
      const v = ops.op_ve_gl_param(this._c, 4, t, pname, 0)[0];
      return pname === 0x912F ? !!v : v;
    }
    generateMipmap(t) { this._s('GenerateMipmap', t); }
    _source(src) {
      if (src && src._src) return this._source(src._src);
      if (src instanceof g.HTMLCanvasElement || (g.OffscreenCanvas && src instanceof g.OffscreenCanvas)) {
        if (src._webgl) return { kind: 2, id: src._webgl._c, w: src.width, h: src.height };
        src._ctx2d?._flush();
        return { kind: 0, id: src._id, w: src.width, h: src.height };
      }
      if (g.HTMLImageElement && src instanceof g.HTMLImageElement) return { kind: 1, url: src.currentSrc || src.src, w: src.naturalWidth, h: src.naturalHeight };
      if (g.ImageData && src instanceof g.ImageData) return { kind: 3, bytes: new Uint8Array(src.data.buffer, src.data.byteOffset, src.data.byteLength), w: src.width, h: src.height };
      if (g.HTMLVideoElement && src instanceof g.HTMLVideoElement) return refuse('a <video> as a texture source');
      return null;
    }
    // Uploads a DOM source through op_ve_gl_tex_staged: `f` 0 texImage2D, 1 texSubImage2D, 2 texImage3D, 3 texSubImage3D.
    _texSource(f, target, level, a2, a3, a4, format, type, source, w, h) {
      const s = this._source(source);
      if (!s) throw new TypeError("Failed to execute 'texImage2D': The provided value is not of type '(ImageBitmap or ImageData or HTMLImageElement or HTMLCanvasElement or HTMLVideoElement or VideoFrame)'.");
      const dims = ops.op_ve_gl_source(s.kind, s.id ?? 0, s.w || 0, s.h || 0, s.url ?? '', s.bytes ?? EMPTY);
      if (!dims.length) return refuse(`a texture source with no pixels (${s.url || 'canvas'})`);
      if ((w !== undefined && w !== dims[0]) || (h !== undefined && h !== dims[1])) return refuse('a DOM texture source uploaded at another size than its own');
      ops.op_ve_gl_tex_staged(this._c, f, target, level, a2, a3, a4, format, type, this._flipY, this._premultiply);
    }
    // Checks and uploads client pixels: `args` are the GL call's arguments before the pointer.
    _texData(name, args, w, h, d, format, type, data, srcOffset) {
      if (data === null || data === undefined) return void this._d(name, args, null, 0);
      if (this._flipY || this._premultiply) return refuse('UNPACK_FLIP_Y_WEBGL or UNPACK_PREMULTIPLY_ALPHA_WEBGL with an ArrayBufferView upload');
      const bytes = viewBytes(data, srcOffset);
      if (!bytes) return this._error(0x0502);
      const need = transferBytes(this._unpack, 0x0CF5, w, h, d, format, type, 0x0CF2, 0x0CF4, 0x0CF3, this._v === 2 ? 0x806E : 0, this._v === 2 ? 0x806D : 0);
      if (need < 0) return this._error(0x0500);
      if (bytes.byteLength < need) return this._error(0x0502);
      this._d(name, args, bytes);
    }
    texImage2D(target, level, ifmt, a, b, c, format, type, pixels, srcOffset = 0) {
      if (arguments.length === 6) return this._texSource(0, target, level, ifmt, 0, 0, a, b, c);
      const [w, h, border] = [a, b, c];
      if (typeof pixels === 'number') return void this._d('TexImage2D', [target, level, ifmt, w, h, border, format, type], null, pixels);
      if (pixels && !ArrayBuffer.isView(pixels)) return this._texSource(0, target, level, ifmt, 0, 0, format, type, pixels, w, h);
      this._texData('TexImage2D', [target, level, ifmt, w, h, border, format, type], w, h, 1, format, type, pixels, srcOffset);
    }
    texSubImage2D(target, level, x, y, a, b, c, type, pixels, srcOffset = 0) {
      if (arguments.length === 7) return this._texSource(1, target, level, x, y, 0, a, b, c);
      const [w, h, format] = [a, b, c];
      if (typeof pixels === 'number') return void this._d('TexSubImage2D', [target, level, x, y, w, h, format, type], null, pixels);
      if (pixels && !ArrayBuffer.isView(pixels)) return this._texSource(1, target, level, x, y, 0, format, type, pixels, w, h);
      if (!pixels) return this._error(0x0501);
      this._texData('TexSubImage2D', [target, level, x, y, w, h, format, type], w, h, 1, format, type, pixels, srcOffset);
    }
    compressedTexImage2D(target, level, ifmt, w, h, border, data, srcOffset = 0, length = 0) {
      if (typeof data === 'number') return refuse('compressedTexImage2D from a pixel unpack buffer');
      const bytes = viewBytes(data, srcOffset, length);
      if (!bytes) return this._error(0x0501);
      this._d('CompressedTexImage2D', [target, level, ifmt, w, h, border, bytes.byteLength], bytes);
    }
    compressedTexSubImage2D(target, level, x, y, w, h, format, data, srcOffset = 0, length = 0) {
      if (typeof data === 'number') return refuse('compressedTexSubImage2D from a pixel unpack buffer');
      const bytes = viewBytes(data, srcOffset, length);
      if (!bytes) return this._error(0x0501);
      this._d('CompressedTexSubImage2D', [target, level, x, y, w, h, format, bytes.byteLength], bytes);
    }
    // A read from the default framebuffer first resolves its samples, as Blink does.
    _fromDefault(fn) {
      if (this._readFb !== null || !this._attrs.antialias) return fn();
      const target = this._v === 2 ? 0x8CA8 : 0x8D40;
      this._s('BindFramebuffer', target, ops.op_ve_gl_resolve(this._c));
      try { return fn(); } finally { this._s('BindFramebuffer', target, this._fb0); }
    }
    copyTexImage2D(target, level, ifmt, x, y, w, h, border) { this._fromDefault(() => this._s('CopyTexImage2D', target, level, ifmt, x, y, w, h, border)); }
    copyTexSubImage2D(target, level, xo, yo, x, y, w, h) { this._fromDefault(() => this._s('CopyTexSubImage2D', target, level, xo, yo, x, y, w, h)); }
    readPixels(x, y, w, h, format, type, dst, dstOffset = 0) {
      if (this._unread) this._present(true);
      if (typeof dst === 'number') return void this._fromDefault(() => this._d('ReadPixels', [x, y, w, h, format, type], null, dst));
      if (!dst) return this._error(0x0501);
      const bytes = viewBytes(dst, dstOffset);
      if (!bytes) return this._error(0x0502);
      const need = transferBytes(this._pack, 0x0D05, w, h, 1, format, type, 0x0D02, 0x0D04, 0x0D03, 0, 0);
      if (need < 0) return this._error(0x0500);
      if (bytes.byteLength < need) return this._error(0x0502);
      this._fromDefault(() => this._d('ReadPixels', [x, y, w, h, format, type], bytes));
    }

    // ---- framebuffers and renderbuffers
    checkFramebufferStatus(target) { return this._s('CheckFramebufferStatus', target); }
    framebufferRenderbuffer(target, att, rbTarget, rb) { this._s('FramebufferRenderbuffer', target, att, rbTarget, this._id(rb)); }
    framebufferTexture2D(target, att, texTarget, tex, level) { this._s('FramebufferTexture2D', target, att, texTarget, this._id(tex), level); }
    renderbufferStorage(target, ifmt, w, h) { this._s('RenderbufferStorage', target, ifmt, w, h); }
    getRenderbufferParameter(target, pname) { return ops.op_ve_gl_param(this._c, 3, target, pname, 0)[0]; }
    getFramebufferAttachmentParameter(target, att, pname) {
      const v = ops.op_ve_gl_param(this._c, 6, target, att, pname)[0];
      if (pname !== 0x8CD1) return v;
      const type = ops.op_ve_gl_param(this._c, 6, target, att, 0x8CD0)[0];
      return type === 0x8D41 ? this._lookup('WebGLRenderbuffer', v) : type === 0x1702 ? this._lookup('WebGLTexture', v) : null;
    }

    // ---- queries
    getParameter(pname) {
      switch (pname) {
        case 0x1F00: return 'WebKit';
        case 0x1F01: return 'WebKit WebGL';
        case 0x1F02: return this._v === 2 ? 'WebGL 2.0 (OpenGL ES 3.0 Chromium)' : 'WebGL 1.0 (OpenGL ES 2.0 Chromium)';
        case 0x8B8C: return this._v === 2 ? 'WebGL GLSL ES 3.00 (OpenGL ES GLSL ES 3.0 Chromium)' : 'WebGL GLSL ES 1.0 (OpenGL ES GLSL ES 1.0 Chromium)';
        case 0x9245: return this._exts.has('webgl_debug_renderer_info') ? ops.op_ve_gl_string(this._c, 0x1F00) : this._enum();
        case 0x9246: return this._exts.has('webgl_debug_renderer_info') ? ops.op_ve_gl_string(this._c, 0x1F01) : this._enum();
        case 0x9240: return this._flipY;
        case 0x9241: return this._premultiply;
        case 0x9243: return this._colorspace;
        case 0x86A3: {
          const count = ops.op_ve_gl_get(this._c, 0, 0x86A2, 0)[0];
          if (count > 16) return refuse('COMPRESSED_TEXTURE_FORMATS with more than 16 formats');
          return new Uint32Array(ops.op_ve_gl_get(this._c, 0, pname, 0).slice(0, count));
        }
        default: break;
      }
      if (pname === 0x8CA6 || pname === 0x8CAA) return pname === 0x8CA6 ? this._drawFb : this._readFb;
      if (this._v === 2 && pname >= DRAW_BUFFER0 && pname < DRAW_BUFFER0 + 16 && this._drawFb === null) {
        const v = ops.op_ve_gl_get(this._c, 0, pname, 0)[0];
        return v === 0x8CE0 ? BACK : v;
      }
      if (this._v === 2 && pname === 0x0C02 && this._readFb === null) {
        const v = ops.op_ve_gl_get(this._c, 0, pname, 0)[0];
        return v === 0x8CE0 ? BACK : v;
      }
      const kind = BINDING_KIND[pname];
      if (kind) {
        const id = ops.op_ve_gl_get(this._c, 0, pname, 0)[0];
        const cls = { buffer: 'WebGLBuffer', program: 'WebGLProgram', framebuffer: 'WebGLFramebuffer', renderbuffer: 'WebGLRenderbuffer', texture: 'WebGLTexture',
          vertexArray: this._v === 2 ? 'WebGLVertexArrayObject' : 'WebGLVertexArrayObjectOES', sampler: 'WebGLSampler' }[kind];
        return this._lookup(cls, id);
      }
      if (pname === 0x0C23) return ops.op_ve_gl_get(this._c, 2, pname, 0).slice(0, 4).map(Boolean);
      if (BOOL_STATE.has(pname)) return this._checked(!!ops.op_ve_gl_get(this._c, 2, pname, 0)[0]);
      if (FLOAT_STATE.has(pname)) return this._checked(ops.op_ve_gl_get(this._c, 1, pname, 0)[0]);
      if (FLOAT_ARRAY[pname]) return this._checked(new Float32Array(ops.op_ve_gl_get(this._c, 1, pname, 0).slice(0, FLOAT_ARRAY[pname])));
      if (INT_ARRAY[pname]) return this._checked(new Int32Array(ops.op_ve_gl_get(this._c, 0, pname, 0).slice(0, INT_ARRAY[pname])));
      const v = ops.op_ve_gl_get(this._c, 0, pname, 0)[0];
      return this._checked(UNSIGNED_STATE.has(pname) ? v >>> 0 : v);
    }
    _enum() { this._error(0x0500); return null; }
    // A state query ANGLE rejected (an enum WebGL does not have) answers null, as Chrome does.
    _checked(v) {
      const e = this._s('GetError');
      if (!e) return v;
      this._err.push(e);
      return e === 0x0500 ? null : v;
    }

    // ---- extensions
    getSupportedExtensions() { return [...(this._v === 2 ? EXT2 : EXT1)]; }
    getExtension(name) {
      const key = String(name).toLowerCase();
      if (this._exts.has(key)) return this._exts.get(key);
      const real = (this._v === 2 ? EXT2 : EXT1).find((e) => e.toLowerCase() === key);
      if (!real) return null;
      const gl = EXT_GL[real];
      if (gl === undefined) return refuse(`getExtension('${real}')`);
      for (const e of gl) if (!ops.op_ve_gl_extension(this._c, e)) return null;
      const [consts, methods] = EXT_API[real];
      const ext = Object.create({ constructor: { name: real } });
      Object.assign(ext, consts);
      const impl = EXT_IMPL[real] || {};
      for (const m of methods) ext[m] = impl[m] ? impl[m].bind(this) : () => refuse(`${real}.${m}`);
      Object.defineProperty(ext, Symbol.toStringTag, { value: real });
      this._exts.set(key, ext);
      return ext;
    }
  }

  // The GL extensions Chrome enables in ANGLE for each WebGL extension (empty: answered by the engine).
  const EXT_GL = {
    ANGLE_instanced_arrays: ['GL_ANGLE_instanced_arrays'],
    EXT_blend_minmax: ['GL_EXT_blend_minmax'],
    EXT_clip_control: ['GL_EXT_clip_control'],
    EXT_color_buffer_float: ['GL_EXT_color_buffer_float'],
    EXT_color_buffer_half_float: ['GL_EXT_color_buffer_half_float'],
    EXT_conservative_depth: ['GL_EXT_conservative_depth'],
    EXT_depth_clamp: ['GL_EXT_depth_clamp'],
    EXT_float_blend: ['GL_EXT_float_blend'],
    EXT_frag_depth: ['GL_EXT_frag_depth'],
    EXT_polygon_offset_clamp: ['GL_EXT_polygon_offset_clamp'],
    EXT_render_snorm: ['GL_EXT_render_snorm'],
    EXT_shader_texture_lod: ['GL_EXT_shader_texture_lod'],
    EXT_sRGB: ['GL_EXT_sRGB'],
    EXT_texture_compression_bptc: ['GL_EXT_texture_compression_bptc'],
    EXT_texture_compression_rgtc: ['GL_EXT_texture_compression_rgtc'],
    EXT_texture_filter_anisotropic: ['GL_EXT_texture_filter_anisotropic'],
    EXT_texture_mirror_clamp_to_edge: ['GL_EXT_texture_mirror_clamp_to_edge'],
    EXT_texture_norm16: ['GL_EXT_texture_norm16'],
    KHR_parallel_shader_compile: ['GL_KHR_parallel_shader_compile'],
    NV_shader_noperspective_interpolation: ['GL_NV_shader_noperspective_interpolation'],
    OES_element_index_uint: ['GL_OES_element_index_uint'],
    OES_fbo_render_mipmap: ['GL_OES_fbo_render_mipmap'],
    OES_sample_variables: ['GL_OES_sample_variables'],
    OES_shader_multisample_interpolation: ['GL_OES_shader_multisample_interpolation'],
    OES_standard_derivatives: ['GL_OES_standard_derivatives'],
    OES_texture_float: ['GL_OES_texture_float'],
    OES_texture_float_linear: ['GL_OES_texture_float_linear'],
    OES_texture_half_float: ['GL_OES_texture_half_float'],
    OES_texture_half_float_linear: ['GL_OES_texture_half_float_linear'],
    OES_vertex_array_object: ['GL_OES_vertex_array_object'],
    WEBGL_clip_cull_distance: ['GL_ANGLE_clip_cull_distance'],
    WEBGL_color_buffer_float: ['GL_CHROMIUM_color_buffer_float_rgba'],
    WEBGL_compressed_texture_astc: ['GL_KHR_texture_compression_astc_ldr'],
    WEBGL_compressed_texture_etc: ['GL_ANGLE_compressed_texture_etc'],
    WEBGL_compressed_texture_etc1: ['GL_OES_compressed_ETC1_RGB8_texture'],
    WEBGL_compressed_texture_pvrtc: ['GL_IMG_texture_compression_pvrtc'],
    WEBGL_compressed_texture_s3tc: ['GL_EXT_texture_compression_dxt1', 'GL_ANGLE_texture_compression_dxt3', 'GL_ANGLE_texture_compression_dxt5'],
    WEBGL_compressed_texture_s3tc_srgb: ['GL_EXT_texture_compression_s3tc_srgb'],
    WEBGL_debug_renderer_info: [],
    WEBGL_depth_texture: ['GL_ANGLE_depth_texture'],
    WEBGL_draw_buffers: ['GL_EXT_draw_buffers'],
    WEBGL_render_shared_exponent: ['GL_QCOM_render_shared_exponent'],
    WEBGL_stencil_texturing: ['GL_ANGLE_stencil_texturing'],
  };

  const EXT_IMPL = {
    ANGLE_instanced_arrays: {
      drawArraysInstancedANGLE(mode, first, count, instances) { this._touch(); this._s('DrawArraysInstancedANGLE', mode, first, count, instances); },
      drawElementsInstancedANGLE(mode, count, type, offset, instances) { this._touch(); this._s('DrawElementsInstancedANGLE', mode, count, type, offset, instances); },
      vertexAttribDivisorANGLE(i, d) { this._s('VertexAttribDivisorANGLE', i, d); },
    },
    OES_vertex_array_object: {
      createVertexArrayOES() { return this._own(new WebGLVertexArrayObjectOES(this, ops.op_ve_gl_object(this._c, KIND.vertexArrayOES, 0))); },
      deleteVertexArrayOES(v) { this._delete(v, KIND.vertexArrayOES); },
      isVertexArrayOES(v) { return !!v && !v._deleted; },
      bindVertexArrayOES(v) { this._s('BindVertexArrayOES', this._id(v)); },
    },
    WEBGL_draw_buffers: {
      drawBuffersWEBGL(list) { this._drawBuffers('DrawBuffersEXT', list); },
    },
  };

  const U = { f: Float32Array, i: Int32Array, ui: Uint32Array };
  for (const [kind, Kind] of Object.entries(U)) {
    for (const c of [1, 2, 3, 4]) {
      const name = `uniform${c}${kind}`;
      const scalar = `Uniform${c}${kind}`;
      WebGLBase.prototype[name] = function (loc, ...v) {
        const l = this._loc(loc);
        if (l !== null) this._s(scalar, l, ...v);
      };
      WebGLBase.prototype[`${name}v`] = function (loc, data, srcOffset = 0, srcLength = 0) {
        this._uv(`${scalar}v`, loc, data, srcOffset, srcLength, Kind, c);
      };
    }
  }
  for (const [shape, comps] of [['2', 4], ['3', 9], ['4', 16], ['2x3', 6], ['3x2', 6], ['2x4', 8], ['4x2', 8], ['3x4', 12], ['4x3', 12]]) {
    WebGLBase.prototype[`uniformMatrix${shape}fv`] = function (loc, transpose, data, srcOffset = 0, srcLength = 0) {
      this._uv(`UniformMatrix${shape}fv`, loc, data, srcOffset, srcLength, Float32Array, comps, !!transpose);
    };
  }
  for (const c of [1, 2, 3, 4]) {
    WebGLBase.prototype[`vertexAttrib${c}fv`] = function (i, data) {
      const v = data instanceof Float32Array ? data : Float32Array.from(data);
      if (v.length < c) return this._error(0x0501);
      this._d(`VertexAttrib${c}fv`, [i], new Uint8Array(v.buffer, v.byteOffset, c * 4));
    };
  }

  // WebGL 1 has no unsigned uniforms or non-square matrices.
  class WebGLRenderingContext extends WebGLBase {}
  class WebGL2RenderingContext extends WebGLBase {
    // ---- WebGL 2 objects
    createVertexArray() { return this._own(new WebGLVertexArrayObject(this, ops.op_ve_gl_object(this._c, KIND.vertexArray, 0))); }
    deleteVertexArray(v) { this._delete(v, KIND.vertexArray); }
    isVertexArray(v) { return !!v && !v._deleted && v instanceof WebGLVertexArrayObject; }
    bindVertexArray(v) { this._s('BindVertexArray', this._id(v)); }
    createSampler() { return this._own(new WebGLSampler(this, ops.op_ve_gl_object(this._c, KIND.sampler, 0))); }
    deleteSampler(s) { this._delete(s, KIND.sampler); }
    isSampler(s) { return !!s && !s._deleted; }
    bindSampler(unit, s) { this._s('BindSampler', unit, this._id(s)); }
    samplerParameteri(s, p, v) { this._s('SamplerParameteri', s._id, p, v); }
    samplerParameterf(s, p, v) { this._s('SamplerParameterf', s._id, p, v); }
    // Every command before a fence has completed once the engine reads the frame back, so a fence is signalled at once.
    fenceSync() { this._s('Flush'); return new WebGLSync(this, 1); }
    deleteSync() {}
    isSync(s) { return s instanceof WebGLSync; }
    clientWaitSync() { this._s('Finish'); return 0x911A; }
    waitSync() {}
    getSyncParameter(s, pname) { return { 0x9112: 0x9116, 0x9113: 0x9119, 0x9114: 0x9117, 0x9115: 0 }[pname] ?? null; }

    // ---- WebGL 2 buffers
    bindBufferBase(target, index, b) { this._s('BindBufferBase', target, index, this._id(b)); }
    bindBufferRange(target, index, b, offset, size) { this._s('BindBufferRange', target, index, this._id(b), offset, size); }
    copyBufferSubData(r, w, ro, wo, size) { this._s('CopyBufferSubData', r, w, ro, wo, size); }
    getBufferSubData(target, offset, dst, dstOffset = 0, length = 0) {
      const bytes = viewBytes(dst, dstOffset, length);
      if (!bytes) return this._error(0x0501);
      if (!ops.op_ve_gl_buffer_read(this._c, target, offset, bytes)) this._error(0x0502);
    }
    getIndexedParameter(target, index) {
      const v = ops.op_ve_gl_get(this._c, 3, target, index)[0];
      return target === 0x8A28 || target === 0x8C8F ? this._lookup('WebGLBuffer', v) : v;
    }

    // ---- WebGL 2 drawing
    drawArraysInstanced(mode, first, count, instances) { this._touch(); this._s('DrawArraysInstanced', mode, first, count, instances); }
    drawElementsInstanced(mode, count, type, offset, instances) { this._touch(); this._s('DrawElementsInstanced', mode, count, type, offset, instances); }
    drawRangeElements(mode, start, end, count, type, offset) { this._touch(); this._s('DrawRangeElements', mode, start, end, count, type, offset); }
    vertexAttribDivisor(i, d) { this._s('VertexAttribDivisor', i, d); }
    vertexAttribIPointer(i, size, type, stride, offset) { this._s('VertexAttribIPointer', i, size, type, stride, offset); }
    vertexAttribI4i(i, x, y, z, w) { this._s('VertexAttribI4i', i, x, y, z, w); }
    vertexAttribI4ui(i, x, y, z, w) { this._s('VertexAttribI4ui', i, x, y, z, w); }
    vertexAttribI4iv(i, v) { const a = Int32Array.from(v.slice(0, 4)); this._d('VertexAttribI4iv', [i], new Uint8Array(a.buffer)); }
    vertexAttribI4uiv(i, v) { const a = Uint32Array.from(v.slice(0, 4)); this._d('VertexAttribI4uiv', [i], new Uint8Array(a.buffer)); }
    _clearBuffer(name, Kind, buffer, drawbuffer, values, srcOffset = 0) {
      const v = (values instanceof Kind ? values : Kind.from(values)).subarray(srcOffset);
      if (v.length < (buffer === 0x1800 ? 4 : 1)) return this._error(0x0501);
      this._touch();
      this._d(name, [buffer, drawbuffer], new Uint8Array(v.buffer, v.byteOffset, v.byteLength));
    }
    clearBufferfv(b, d, v, o) { this._clearBuffer('ClearBufferfv', Float32Array, b, d, v, o); }
    clearBufferiv(b, d, v, o) { this._clearBuffer('ClearBufferiv', Int32Array, b, d, v, o); }
    clearBufferuiv(b, d, v, o) { this._clearBuffer('ClearBufferuiv', Uint32Array, b, d, v, o); }
    clearBufferfi(b, d, depth, stencil) { this._touch(); this._s('ClearBufferfi', b, d, depth, stencil); }
    _drawBuffers(name, list) {
      const mapped = Uint32Array.from(list, (b) => (this._drawFb === null && b === BACK ? 0x8CE0 : b));
      this._d(name, [mapped.length], new Uint8Array(mapped.buffer));
    }
    drawBuffers(list) { this._drawBuffers('DrawBuffers', list); }
    readBuffer(src) { this._s('ReadBuffer', this._readFb === null && src === BACK ? 0x8CE0 : src); }
    blitFramebuffer(x0, y0, x1, y1, dx0, dy0, dx1, dy1, mask, filter) {
      this._touch();
      this._fromDefault(() => this._s('BlitFramebuffer', x0, y0, x1, y1, dx0, dy0, dx1, dy1, mask, filter));
    }
    invalidateFramebuffer(target, list) {
      const fbo = (target === 0x8CA8 ? this._readFb : this._drawFb) !== null;
      const names = Uint32Array.from(list, (a) => (fbo ? a : { 0x1800: 0x8CE0, 0x1801: 0x8D00, 0x1802: 0x8D20 }[a] ?? a));
      this._d('InvalidateFramebuffer', [target, names.length], new Uint8Array(names.buffer));
    }
    invalidateSubFramebuffer() { return refuse('invalidateSubFramebuffer'); }
    framebufferTextureLayer(target, att, tex, level, layer) { this._s('FramebufferTextureLayer', target, att, this._id(tex), level, layer); }
    renderbufferStorageMultisample(target, samples, ifmt, w, h) { this._s('RenderbufferStorageMultisample', target, samples, ifmt, w, h); }
    getInternalformatParameter(target, ifmt, pname) {
      if (pname !== 0x80A9) return refuse(`getInternalformatParameter(${pname})`);
      const count = ops.op_ve_gl_param(this._c, 10, target, ifmt, 0x9380)[0];
      return new Int32Array(ops.op_ve_gl_param(this._c, 10, target, ifmt, pname).slice(0, count));
    }

    // ---- WebGL 2 textures
    texStorage2D(target, levels, ifmt, w, h) { this._s('TexStorage2D', target, levels, ifmt, w, h); }
    texStorage3D(target, levels, ifmt, w, h, d) { this._s('TexStorage3D', target, levels, ifmt, w, h, d); }
    texImage3D(target, level, ifmt, w, h, d, border, format, type, pixels, srcOffset = 0) {
      if (typeof pixels === 'number') return void this._d('TexImage3D', [target, level, ifmt, w, h, d, border, format, type], null, pixels);
      if (pixels && !ArrayBuffer.isView(pixels)) {
        if (d !== 1) return refuse('texImage3D from a DOM source with depth above 1');
        return this._texSource(2, target, level, ifmt, 0, 0, format, type, pixels, w, h);
      }
      this._texData('TexImage3D', [target, level, ifmt, w, h, d, border, format, type], w, h, d, format, type, pixels, srcOffset);
    }
    texSubImage3D(target, level, x, y, z, w, h, d, format, type, pixels, srcOffset = 0) {
      if (typeof pixels === 'number') return void this._d('TexSubImage3D', [target, level, x, y, z, w, h, d, format, type], null, pixels);
      if (pixels && !ArrayBuffer.isView(pixels)) {
        if (d !== 1) return refuse('texSubImage3D from a DOM source with depth above 1');
        return this._texSource(3, target, level, x, y, z, format, type, pixels, w, h);
      }
      if (!pixels) return this._error(0x0501);
      this._texData('TexSubImage3D', [target, level, x, y, z, w, h, d, format, type], w, h, d, format, type, pixels, srcOffset);
    }
    copyTexSubImage3D(target, level, xo, yo, zo, x, y, w, h) { this._fromDefault(() => this._s('CopyTexSubImage3D', target, level, xo, yo, zo, x, y, w, h)); }
    compressedTexImage3D() { return refuse('compressedTexImage3D'); }
    compressedTexSubImage3D() { return refuse('compressedTexSubImage3D'); }

    // ---- WebGL 2 programs
    getFragDataLocation(p, name) { return ops.op_ve_gl_named(this._c, 4, p._id, 0, String(name)); }
    getUniformBlockIndex(p, name) { return ops.op_ve_gl_named(this._c, 3, p._id, 0, String(name)) >>> 0; }
    uniformBlockBinding(p, index, binding) { this._s('UniformBlockBinding', p._id, index, binding); }
    getActiveUniformBlockParameter(p, index, pname) {
      if (pname === 0x8A43) {
        const count = ops.op_ve_gl_param(this._c, 9, p._id, index, 0x8A42)[0];
        if (count > 64) return refuse('a uniform block with more than 64 uniforms');
        return new Uint32Array(ops.op_ve_gl_param(this._c, 9, p._id, index, pname).slice(0, count));
      }
      const v = ops.op_ve_gl_param(this._c, 9, p._id, index, pname)[0];
      return pname === 0x8A44 || pname === 0x8A46 ? !!v : v;
    }
  }
  const WEBGL2_ONLY_UNIFORMS = Object.getOwnPropertyNames(WebGLBase.prototype).filter((m) => /^uniform\d+ui|^uniformMatrix\dx\d/.test(m));
  for (const m of WEBGL2_ONLY_UNIFORMS) {
    WebGL2RenderingContext.prototype[m] = WebGLBase.prototype[m];
    delete WebGLBase.prototype[m];
  }
  for (const m of ['getUniformIndices', 'getActiveUniforms', 'getActiveUniformBlockName', 'getQuery', 'getQueryParameter', 'getSamplerParameter',
    'getTransformFeedbackVarying', 'transformFeedbackVaryings', 'createQuery', 'deleteQuery', 'isQuery', 'beginQuery', 'endQuery',
    'createTransformFeedback', 'deleteTransformFeedback', 'isTransformFeedback', 'bindTransformFeedback', 'beginTransformFeedback', 'endTransformFeedback',
    'pauseTransformFeedback', 'resumeTransformFeedback', 'drawingBufferStorage']) {
    WebGL2RenderingContext.prototype[m] = () => refuse(m);
  }
  WebGLBase.prototype.drawingBufferStorage = () => refuse('drawingBufferStorage');
  for (const [cls, consts] of [[WebGLRenderingContext, K1], [WebGL2RenderingContext, K]]) {
    for (const [k, v] of Object.entries(consts)) {
      Object.defineProperty(cls, k, { value: v, enumerable: true });
      Object.defineProperty(cls.prototype, k, { value: v, enumerable: true });
    }
  }
  hide('WebGLRenderingContext', WebGLRenderingContext);
  hide('WebGL2RenderingContext', WebGL2RenderingContext);

  const DEFAULTS = { alpha: true, antialias: true, depth: true, desynchronized: false, failIfMajorPerformanceCaveat: false, powerPreference: 'default',
    premultipliedAlpha: true, preserveDrawingBuffer: false, stencil: false, xrCompatible: false };
  const attributesOf = (options) => {
    const o = options || {};
    const out = { ...DEFAULTS };
    for (const k of Object.keys(DEFAULTS)) if (o[k] !== undefined) out[k] = typeof DEFAULTS[k] === 'boolean' ? !!o[k] : String(o[k]);
    return out;
  };
  const contextFor = (canvas, kind, options) => {
    const version = kind === 'webgl2' ? 2 : 1;
    if (canvas._webgl) return canvas._webgl._v === version ? canvas._webgl : null;
    if (canvas._ctx2d || canvas._gpu) return null;
    let ctx;
    try {
      ctx = new (version === 2 ? WebGL2RenderingContext : WebGLRenderingContext)(canvas, version, attributesOf(options));
    } catch (e) {
      g.reportError(new Error(`getContext('${kind}'): ${e.message}`));
      return null;
    }
    Object.defineProperty(canvas, '_webgl', { value: ctx, configurable: true });
    return ctx;
  };
  proto.getContext = function getContext(kind, options) {
    if (isWebGL(kind)) return contextFor(this, kind === 'webgl2' ? 'webgl2' : 'webgl', options);
    if (this._webgl) return null;
    return previous.call(this, kind, options);
  };
  const dataUrl = proto.toDataURL;
  proto.toDataURL = function toDataURL(...a) {
    if (this._webgl) return refuse('toDataURL of a WebGL canvas');
    return dataUrl.apply(this, a);
  };
  for (const dim of ['width', 'height']) {
    const d = Object.getOwnPropertyDescriptor(proto, dim);
    Object.defineProperty(proto, dim, { ...d, set(v) { d.set.call(this, v); if (this._webgl) this._webgl._resize(); } });
  }

  const flushBefore = __ve.flushCanvases;
  __ve.flushCanvases = (seen) => {
    if (flushBefore) flushBefore(seen);
    for (const c of live) c._present(seen);
  };
})();
