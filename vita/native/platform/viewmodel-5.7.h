enum { VIEW_SIDE85=128, VIEW_AREA85=VIEW_SIDE85*VIEW_SIDE85, VIEW_BYTES85=VIEW_AREA85*2 };
static vita2d_texture view_tex25[64];
static uint16_t *view_pixels500;
static vita2d_texture_vertex *view_gpu25;
static uint16_t *view_indices020;
/* prepare57 caps source wedges independent of the number of face indices. */
enum { VIEW_WEDGES020=10000, VIEW_HAND_INDICES020=21000, VIEW_FOOT020=1024, VIEW_DRAW_RANGES020=32 };
extern int leaf_indexed94(const vita2d_texture *,SceGxmPrimitiveType,const vita2d_texture_vertex *,size_t,unsigned,const uint16_t *);
static int viewmodel25_init(void){
    if(view_pixels500)return 1;
    SceUID uid;
    const size_t vertices=2*VIEW_WEDGES020+VIEW_FOOT020;
    const size_t indices=VIEW_HAND_INDICES020+VIEW_FOOT020+2*VIEW_DRAW_RANGES020;
    unsigned char *block=gpu_alloc(SCE_KERNEL_MEMBLOCK_TYPE_USER_RW_UNCACHE,
        64*VIEW_BYTES85+vertices*sizeof(vita2d_texture_vertex)+indices*sizeof(uint16_t),
        4096,SCE_GXM_MEMORY_ATTRIB_READ,&uid);
    if(!block)return 0;
    view_gpu25=(vita2d_texture_vertex*)(block+64*VIEW_BYTES85);
    view_indices020=(uint16_t*)(view_gpu25+vertices);
    view_pixels500=(uint16_t*)block;
    return 1;
}

static unsigned view_textures018[2];
static int view_configure018(unsigned bank,uint16_t *pixels,const uint16_t (*sizes)[2]){
    unsigned used=0,largest=0,count=0;
    while(count<32 && sizes[count][0]){
        const unsigned w=sizes[count][0],h=sizes[count][1],area=w*h;
        if(w<8 || h<8 || w>512 || h>512 || (w&(w-1)) || (h&(h-1)) || area>32*VIEW_AREA85-used)return 0;
        vita2d_texture *t=view_tex25+bank*32+count;
        if(sceGxmTextureInitLinear(&t->gxm_tex,pixels+used,SCE_GXM_TEXTURE_FORMAT_R5G6B5,w,h,0)<0)return 0;
        vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        sceGxmTextureSetUAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        sceGxmTextureSetVAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        const unsigned edge=w>h?w:h;
        if(edge>largest)largest=edge;
        used+=area;
        count++;
    }
    view_textures018[bank]=count;
#if P2_DEV29
    char msg[100];
    snprintf(msg,sizeof msg,"VIEW018 bank=%u textures=%u max_side=%u bytes=%u",bank,count,largest,used*2u);
    runtime_console_line(msg);
#endif
    return count!=0;
}

extern void view_refresh55(void);
extern uint32_t view_left85(vita2d_texture_vertex*,uint32_t);
extern uint32_t view_frame55(uint32_t,vita2d_texture_vertex*,uint32_t,uint16_t*,uint32_t,uint16_t*,uint32_t (*)[2],float*,uint16_t (*)[2]);
extern void view_retry018(uint32_t);
_Static_assert(sizeof(vita2d_texture_vertex)==5*sizeof(float),"view vertex stride");
static void viewmodel25_draw(void){
    if(!view_pixels500)return;
    for(unsigned bank=0;bank<2;bank++){
        vita2d_texture_vertex *dst=view_gpu25+(bank?VIEW_WEDGES020:0);
        uint16_t *indices=view_indices020+(bank?VIEW_HAND_INDICES020+VIEW_DRAW_RANGES020:0);
        const unsigned vertex_cap=bank?VIEW_FOOT020:VIEW_WEDGES020;
        const unsigned index_cap=bank?VIEW_FOOT020:VIEW_HAND_INDICES020;
        uint32_t ranges[32][2];
        float fov;
        uint16_t sizes[32][2]={{0}};
        uint16_t *pixels=view_pixels500+bank*32*VIEW_AREA85;
        unsigned n=view_frame55(bank,dst,vertex_cap,indices,index_cap,pixels,ranges,&fov,sizes);
        if(!n||n>32)continue;
        if(sizes[0][0] && !view_configure018(bank,pixels,sizes)){
            view_textures018[bank]=0;
            view_retry018(bank);
            continue;
        }
        if(!(fov>0.f && fov<180.f))continue;
        /* DrawActor specifies horizontal FOV. X is already camera-space depth. */
        const float zoom=1.f/tanf(fov*(3.14159265358979323846f/360.f)), k=.064f;
        const float matrix[16]={0,0,k,1, zoom,0,0,0, 0,zoom*(960.f/544.f),0,0, 0,0,-2.f*k,0};
        memcpy(_vita2d_ortho_matrix,matrix,sizeof matrix);
        vita2d_texture_vertex *left=view_gpu25+VIEW_WEDGES020+VIEW_FOOT020;
        unsigned nleft=bank?0:view_left85(left,VIEW_WEDGES020);
        unsigned used=0,index_offset=0;
        for(unsigned j=0;j<n;j++){
            unsigned tex=ranges[j][0],count=ranges[j][1];
            if(tex>=view_textures018[bank]||!count||count%3||count>index_cap-used)break;
            leaf_indexed94(view_tex25+bank*32+tex,SCE_GXM_PRIMITIVE_TRIANGLES,dst,count,0xffffffff,indices+index_offset);
            if(nleft)
                leaf_indexed94(view_tex25+bank*32+tex,SCE_GXM_PRIMITIVE_TRIANGLES,left,count,0xffffffff,indices+index_offset);
            index_offset+=(count+1u)&~1u;
            used+=count;
        }
        if(!bank)weapon_effect57();
    }
}
