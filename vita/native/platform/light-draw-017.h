extern SceGxmVertexProgram *light_vertex017;
extern SceGxmFragmentProgram *light_fragment017;
extern const SceGxmProgramParameter *light_wvp017,*light_tint017;

static inline void light_end_span017(void){
    if(!opaque66.light_mode)return;
    set_texture_tint_program();
    opaque66.light_mode=0;
    opaque66.last=NULL;
    opaque66.light_last=NULL;
}

int draw_light017(const vita2d_texture *base,const SceGxmTexture *light,const vita2d_texture_vertex *v,
                  const uint16_t *uv,unsigned count,unsigned flash){
    if(!opaque66.matrix||!light_vertex017||!light_fragment017||flash>15u)return 0;
    if(!opaque66.light_matrix){
        void *matrix=vita2d_pool_memalign(64,64);
        if(!matrix||sceGxmSetUniformDataF(matrix,light_wvp017,0,16,_vita2d_ortho_matrix)<0)return 0;
        opaque66.light_matrix=matrix;
    }
    if(!opaque66.light_tint[flash]){
        void *tint=vita2d_pool_memalign(64,64);
        const float rgba[4]={1.f-flash*(11.f/256.f),1.f-flash*(7.f/256.f),1.f-flash*(3.f/256.f),1.f};
        if(!tint||sceGxmSetUniformDataF(tint,light_tint017,0,4,rgba)<0)return 0;
        opaque66.light_tint[flash]=tint;
    }
    SceGxmContext *ctx=_vita2d_context;
    if(!opaque66.light_mode){
        sceGxmSetVertexProgram(ctx,light_vertex017);
        sceGxmSetFragmentProgram(ctx,light_fragment017);
        opaque66.light_mode=1;
    }
    if(sceGxmSetVertexDefaultUniformBuffer(ctx,opaque66.light_matrix)<0 ||
       sceGxmSetFragmentDefaultUniformBuffer(ctx,opaque66.light_tint[flash])<0)return 0;
    if(base!=opaque66.last){
        sceGxmSetFragmentTexture(ctx,0,&base->gxm_tex);
        opaque66.last=base;
    }else ++opaque66.binds;
    if(light!=opaque66.light_last){
        sceGxmSetFragmentTexture(ctx,1,light);
        opaque66.light_last=light;
    }
    sceGxmSetVertexStream(ctx,0,v);
    sceGxmSetVertexStream(ctx,1,uv);
    if(sceGxmDraw(ctx,SCE_GXM_PRIMITIVE_TRIANGLES,SCE_GXM_INDEX_FORMAT_U16,vita2d_get_linear_indices(),count)<0)return 0;
    ++opaque66.draws;
    return 1;
}
