/* Animated opaque Combiner surfaces. No dynamic texture uploads.
 * A fully mixed tile is always available when transient space runs out. */
typedef struct {
    vita2d_texture layer[2];
    float uv[2][8],delta[2][2];
    unsigned ready;
} Flow016;
static Flow016 flows016[4];
static unsigned nflow016;
static unsigned char flow_idx016[MAX_TEXTURES];
extern SceGxmFragmentProgram *modulate016;
static float scene_clock016(void);
static int flow_layers016(unsigned index,uint16_t *base,float uv[2][8]){
    if(nflow016>=4 || index>=MAX_TEXTURES)return 0;
    Flow016 *f=&flows016[nflow016];
    memset(f,0,sizeof *f);
    memcpy(f->uv,uv,sizeof f->uv);
    for(unsigned i=0;i<2;++i){
        for(unsigned j=0;j<8;++j)if(!isfinite(uv[i][j])||fabsf(uv[i][j])>1024.f)return 0;
        vita2d_texture *a=f->layer+i;
        if(sceGxmTextureInitLinear(&a->gxm_tex,base+(i+1)*16384,SCE_GXM_TEXTURE_FORMAT_R5G6B5,128,128,0)<0)return 0;
        vita2d_texture_set_filters(a,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        sceGxmTextureSetUAddrMode(&a->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        sceGxmTextureSetVAddrMode(&a->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
    }
    flow_idx016[index]=(unsigned char)++nflow016;
    return 1;
}
static void flow_begin016(void){
    if(!nflow016)return;
    const float clock=scene_clock016();
    for(unsigned i=0;i<nflow016;i++){
        Flow016 *f=&flows016[i];
        f->ready=modulate016 && isfinite(clock);
        if(!f->ready)continue;
        for(unsigned layer=0;layer<2;layer++){
            const float *q=f->uv[layer];
            for(unsigned k=0;k<2;k++){
                float a=clock*q[k];
                float d=a-floorf(a);
                if(q[k+6]!=0.f){
                    const float u=clock*q[k+2],tau=6.28318530718f;
                    d+=sinf((u-truncf(u)+q[k+4]*tau)*tau)*q[k+6];
                }
                f->delta[layer][k]=d;
            }
        }
    }
}
extern int flow_draw016(const vita2d_texture *,const vita2d_texture_vertex *,unsigned,unsigned,
                        const SceGxmTexture *,const uint16_t *,unsigned);
static int flow_visible016(unsigned index,unsigned start,unsigned n,unsigned tint,
                           const SceGxmTexture *light,const uint16_t *uv,unsigned flash){
    Flow016 *f=&flows016[index-1];
    if(!f->ready || n>1365)return 0;
    const unsigned bytes=3*n*sizeof(vita2d_texture_vertex);
    if(vita2d_pool_free_space()<2*bytes+205000u)return 0;
    vita2d_texture_vertex *v=vita2d_pool_memalign(2*bytes,16);
    if(!v)return 0;
    const vita2d_texture_vertex *p=face600(start);
    for(unsigned i=0;i<2;i++){
        vita2d_texture_vertex *dst=v+3*i*n;
        for(unsigned j=0;j<3*n;j++){
            dst[j]=p[j];dst[j].u+=f->delta[i][0];dst[j].v+=f->delta[i][1];
        }
    }
    return flow_draw016(f->layer,v,3*n,tint,light,uv,flash);
}
