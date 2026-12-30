enum { VIEW_SIDE85=128, VIEW_AREA85=VIEW_SIDE85*VIEW_SIDE85, VIEW_BYTES85=VIEW_AREA85*2 };
static vita2d_texture view_tex25[64];
static uint16_t *view_pixels500;
static vita2d_texture_vertex *view_gpu25;
static int viewmodel25_init(void){
    if(view_pixels500)return 1;
    SceUID uid;
    unsigned char *block=gpu_alloc(SCE_KERNEL_MEMBLOCK_TYPE_USER_RW_UNCACHE,64*VIEW_BYTES85+(21000+1024+21000)*sizeof(vita2d_texture_vertex),4096,SCE_GXM_MEMORY_ATTRIB_READ,&uid);
    if(!block)return 0;
    view_gpu25=(vita2d_texture_vertex*)(block+64*VIEW_BYTES85);
    for(unsigned i=0;i<64;i++){
        vita2d_texture *t=view_tex25+i;
        if(sceGxmTextureInitLinear(&t->gxm_tex,block+VIEW_BYTES85*i,SCE_GXM_TEXTURE_FORMAT_R5G6B5,VIEW_SIDE85,VIEW_SIDE85,0)<0)goto bad;
        vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        sceGxmTextureSetUAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        sceGxmTextureSetVAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
    }
    view_pixels500=(uint16_t*)block;
    return 1;
bad:
    gpu_free(uid);return 0;
}

extern void view_refresh55(void);
extern uint32_t view_left85(vita2d_texture_vertex*,uint32_t);
extern uint32_t view_frame55(uint32_t,vita2d_texture_vertex*,uint32_t,uint16_t*,uint32_t (*)[2],float*);
_Static_assert(sizeof(vita2d_texture_vertex)==5*sizeof(float),"view vertex stride");
static void viewmodel25_draw(void){
    if(!view_pixels500)return;
    for(unsigned bank=0;bank<2;bank++){
        vita2d_texture_vertex *dst=view_gpu25+(bank?21000:0);
        const unsigned cap=bank?1024:21000;
        uint32_t ranges[32][2];
        float fov;
        unsigned n=view_frame55(bank,dst,cap,view_pixels500+bank*32*VIEW_AREA85,ranges,&fov);
        if(!n||n>32||!(fov>0.f && fov<180.f))continue;
        /* DrawActor specifies horizontal FOV. X is already camera-space depth. */
        const float zoom=1.f/tanf(fov*(3.14159265358979323846f/360.f)), k=.064f;
        const float matrix[16]={0,0,k,1, zoom,0,0,0, 0,zoom*(960.f/544.f),0,0, 0,0,-2.f*k,0};
        memcpy(_vita2d_ortho_matrix,matrix,sizeof matrix);
        vita2d_texture_vertex *left=view_gpu25+21000+1024;
        unsigned nleft=bank?0:view_left85(left,21000);
        unsigned used=0;
        for(unsigned j=0;j<n;j++){
            unsigned tex=ranges[j][0],count=ranges[j][1];
            if(tex>=32||!count||count%3||count>cap-used)break;
            vita2d_draw_array_textured(view_tex25+bank*32+tex,SCE_GXM_PRIMITIVE_TRIANGLES,dst+used,count,0xffffffff);
            if(nleft && used<=nleft && count<=nleft-used)
                vita2d_draw_array_textured(view_tex25+bank*32+tex,SCE_GXM_PRIMITIVE_TRIANGLES,left+used,count,0xffffffff);
            used+=count;
        }
        if(!bank)weapon_effect57();
    }
}
