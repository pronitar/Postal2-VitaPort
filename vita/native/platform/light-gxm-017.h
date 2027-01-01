#include "light_gxp.h"

SceGxmVertexProgram *light_vertex017;
SceGxmFragmentProgram *light_fragment017;
const SceGxmProgramParameter *light_wvp017, *light_tint017;
static SceGxmShaderPatcherId light_ids017[2];
static unsigned light_registered017;


SceGxmFragmentProgram *light_cut_program017;
static SceGxmShaderPatcherId light_cut_id017;
static void load_cut017(SceGxmMultisampleMode msaa) {
    const SceGxmProgram *p=(const SceGxmProgram*)light_cut_gxp;
    if(!light_vertex017||!light_fragment017||sceGxmProgramCheck(p)<0||
       sceGxmShaderPatcherRegisterProgram(shaderPatcher,p,&light_cut_id017)<0)return;
    if(sceGxmShaderPatcherCreateFragmentProgram(shaderPatcher,light_cut_id017,
       SCE_GXM_OUTPUT_REGISTER_FORMAT_UCHAR4,msaa,NULL,(const SceGxmProgram*)light_v_gxp,&light_cut_program017)<0||!light_cut_program017){
        sceGxmShaderPatcherUnregisterProgram(shaderPatcher,light_cut_id017);
        light_cut_program017=NULL;
    }
}

SceGxmFragmentProgram *flow_program017;
const SceGxmProgramParameter *flow_param017;
static SceGxmShaderPatcherId flow_id017;
static void load_flow017(SceGxmMultisampleMode msaa){
    const SceGxmProgram *p=(const SceGxmProgram*)light_flow_gxp;
    if(!light_vertex017||!light_fragment017||sceGxmProgramCheck(p)<0)return;
    flow_param017=sceGxmProgramFindParameterByName(p,"flowParam");
    if(!flow_param017||sceGxmShaderPatcherRegisterProgram(shaderPatcher,p,&flow_id017)<0)return;
    if(sceGxmShaderPatcherCreateFragmentProgram(shaderPatcher,flow_id017,
       SCE_GXM_OUTPUT_REGISTER_FORMAT_UCHAR4,msaa,NULL,(const SceGxmProgram*)light_v_gxp,&flow_program017)<0||!flow_program017){
        sceGxmShaderPatcherUnregisterProgram(shaderPatcher,flow_id017);
        flow_program017=NULL;
    }
}
static void release_light_programs017(void){
    if(flow_program017){
        sceGxmShaderPatcherReleaseFragmentProgram(shaderPatcher,flow_program017);
        sceGxmShaderPatcherUnregisterProgram(shaderPatcher,flow_id017);
        flow_program017=NULL;
    }
    if(light_cut_program017) {
        sceGxmShaderPatcherReleaseFragmentProgram(shaderPatcher,light_cut_program017);
        sceGxmShaderPatcherUnregisterProgram(shaderPatcher,light_cut_id017);
        light_cut_program017=NULL;
    }
    if(light_fragment017) sceGxmShaderPatcherReleaseFragmentProgram(shaderPatcher,light_fragment017);
    if(light_vertex017) sceGxmShaderPatcherReleaseVertexProgram(shaderPatcher,light_vertex017);
    while(light_registered017) sceGxmShaderPatcherUnregisterProgram(shaderPatcher,light_ids017[--light_registered017]);
    light_vertex017=NULL;
    light_fragment017=NULL;
}

static void load_light_programs017(SceGxmMultisampleMode msaa){
    const SceGxmProgram *vs=(const SceGxmProgram*)light_v_gxp;
    const SceGxmProgram *fs=(const SceGxmProgram*)light_f_gxp;
    if(sceGxmProgramCheck(vs)<0 || sceGxmProgramCheck(fs)<0) return;
    const SceGxmProgramParameter *pos=sceGxmProgramFindParameterByName(vs,"aPosition");
    const SceGxmProgramParameter *uv=sceGxmProgramFindParameterByName(vs,"aTexcoord");
    const SceGxmProgramParameter *light=sceGxmProgramFindParameterByName(vs,"aLightcoord");
    light_wvp017=sceGxmProgramFindParameterByName(vs,"wvp");
    light_tint017=sceGxmProgramFindParameterByName(fs,"uTintColor");
    if(!pos || !uv || !light || !light_wvp017 || !light_tint017) return;
    if(sceGxmShaderPatcherRegisterProgram(shaderPatcher,vs,&light_ids017[0])<0) return;
    light_registered017=1;
    if(sceGxmShaderPatcherRegisterProgram(shaderPatcher,fs,&light_ids017[1])<0){release_light_programs017();return;}
    light_registered017=2;
    const SceGxmVertexAttribute attr[]={
        {.streamIndex=0,.offset=0,.format=SCE_GXM_ATTRIBUTE_FORMAT_F32,.componentCount=3,.regIndex=sceGxmProgramParameterGetResourceIndex(pos)},
        {.streamIndex=0,.offset=12,.format=SCE_GXM_ATTRIBUTE_FORMAT_F32,.componentCount=2,.regIndex=sceGxmProgramParameterGetResourceIndex(uv)},
        {.streamIndex=1,.offset=0,.format=SCE_GXM_ATTRIBUTE_FORMAT_U16N,.componentCount=2,.regIndex=sceGxmProgramParameterGetResourceIndex(light)},
    };
    const SceGxmVertexStream stream[]={
        {.stride=sizeof(vita2d_texture_vertex),.indexSource=SCE_GXM_INDEX_SOURCE_INDEX_16BIT},
        {.stride=4,.indexSource=SCE_GXM_INDEX_SOURCE_INDEX_16BIT},
    };
    if(sceGxmShaderPatcherCreateVertexProgram(shaderPatcher,light_ids017[0],attr,3,stream,2,&light_vertex017)<0 ||
       sceGxmShaderPatcherCreateFragmentProgram(shaderPatcher,light_ids017[1],SCE_GXM_OUTPUT_REGISTER_FORMAT_UCHAR4,
          msaa,NULL,vs,&light_fragment017)<0) release_light_programs017();
}
