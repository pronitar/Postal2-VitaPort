#include "light-ubc-layout-017.h"

static int copy_light_page017(const Source500 *file,unsigned i,uint8_t *data){
    const LightPage017 *p=light_header017.page+i;
    const unsigned w=p->width/4,h=p->height/4,tile=w<h?w:h;
    const unsigned row_bytes=8u*w;
    uint8_t row[2048];
    for(unsigned y=0;y<h;y++){
        if(!direct_read53d(file,p->dxt+y*row_bytes,row,row_bytes))return 0;
        light_store_bc1_row017(data,row,w,tile,y);
    }
    SceGxmTexture *texture=light_tex017+i;
    if(sceGxmTextureInitSwizzled(texture,data,SCE_GXM_TEXTURE_FORMAT_UBC1_ABGR,p->width,p->height,0)<0)return 0;
    sceGxmTextureSetMinFilter(texture,SCE_GXM_TEXTURE_FILTER_LINEAR);
    sceGxmTextureSetMagFilter(texture,SCE_GXM_TEXTURE_FILTER_LINEAR);
    sceGxmTextureSetUAddrMode(texture,SCE_GXM_TEXTURE_ADDR_CLAMP);
    sceGxmTextureSetVAddrMode(texture,SCE_GXM_TEXTURE_ADDR_CLAMP);
    return 1;
}

static unsigned load_light_scene017(const Source500 *file,unsigned base_bytes){
    const unsigned budget=46u*1024u*1024u,block=256u*1024u;
    if(!light_header017.faces || !light_vertex017 || !light_fragment017 || base_bytes>=budget)return 0;
    const size_t uv_bytes=12u*light_header017.faces;
    const size_t uv_allocation=(uv_bytes+4095u)&~(size_t)4095u;
    if(uv_allocation>=budget-base_bytes)return 0;
    const size_t spare=(budget-base_bytes-uv_allocation)&~(size_t)(block-1);
    size_t texture_bytes=0;
    for(unsigned i=0;i<light_header017.pages;i++){
        const LightPage017 *p=light_header017.page+i;
        if(light_hits017[i])texture_bytes+=p->width*p->height/2u;
    }
    size_t allocation=(texture_bytes+block-1)&~(size_t)(block-1);
    if(allocation>spare)allocation=spare;
    if(!allocation)return 0;
    uint16_t *uv=gpu_alloc(SCE_KERNEL_MEMBLOCK_TYPE_USER_RW,uv_bytes,64,SCE_GXM_MEMORY_ATTRIB_READ,&light_uid017);
    if(!uv){light_uid017=-1;return 0;}
    if(!direct_read53d(file,light_header017.uv_offset,uv,uv_bytes)){release_light_scene017();return 0;}
    uint8_t *video=NULL;
    for(;allocation;allocation-=block){
        video=gpu_alloc(SCE_KERNEL_MEMBLOCK_TYPE_USER_CDRAM_RW,allocation,64,SCE_GXM_MEMORY_ATTRIB_READ,&light_atlas_uid017);
        if(video)break;
        light_atlas_uid017=-1;
    }
    if(!video){release_light_scene017();return 0;}
    unsigned loaded=0;
    size_t used=0;
    for(unsigned attempt=0;attempt<light_header017.pages;attempt++){
        unsigned i=0;
        for(unsigned j=1;j<light_header017.pages;j++)if(light_hits017[j]>light_hits017[i])i=j;
        if(!light_hits017[i])break;
        light_hits017[i]=0;
        const LightPage017 *p=light_header017.page+i;
        const size_t bytes=p->width*p->height/2u;
        if(bytes>allocation-used || !copy_light_page017(file,i,video+used))continue;
        used+=bytes;
        light_loaded017|=1u<<i;
        loaded++;
    }
    if(loaded){light_uv017=uv;light_resident017=uv_allocation+allocation;}
    else release_light_scene017();
    return loaded;
}
