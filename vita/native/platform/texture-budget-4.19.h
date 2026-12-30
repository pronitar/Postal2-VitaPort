#ifndef POSTAL_TEXTURE_BUDGET_419_H
#define POSTAL_TEXTURE_BUDGET_419_H

/* PVS6 RWSBlock 5100. These BSP-only repeating surfaces begin at least
   1,384 units beyond the protected office/combat rectangle. No foliage masks. */
static const uint8_t rws_background419[]={2,7,8,10,12,30,43,48,94,96,97,120};
static const uint8_t suburbs_leaf256_419[]={4,9};
static int rws_half419(unsigned slot){
    for(unsigned i=0;i<sizeof rws_background419;i++)if(rws_background419[i]==slot)return 1;
    return 0;
}
static int suburbs_emergency_half419(unsigned slot){
    for(unsigned i=0;i<sizeof suburbs_leaf256_419;i++)if(suburbs_leaf256_419[i]==slot)return 0;
    return 1;
}

/* Retry the dense Suburbs-1 texture set at 128 px only when the full-size
   allocation fails. Both allocations use the same GPU memory fallbacks. */
static unsigned char *allocate_scene_pixels419(uint32_t required,unsigned count,int suburbs,
    uint32_t *budget,int *reduced,SceUID *uid){
    *budget=required;
    *reduced=0;
    unsigned char *buffer=gpu_alloc(SCE_KERNEL_MEMBLOCK_TYPE_USER_RW_UNCACHE,required,4096,
        SCE_GXM_MEMORY_ATTRIB_READ,uid);
    if(buffer||!suburbs || count>(UINT32_MAX-98304u*sizeof suburbs_leaf256_419)/32768u)return buffer;
    uint32_t minimum=count*32768u+98304u*sizeof suburbs_leaf256_419;
    if(!minimum||minimum>=required)return NULL;
    buffer=gpu_alloc(SCE_KERNEL_MEMBLOCK_TYPE_USER_RW_UNCACHE,minimum,4096,
        SCE_GXM_MEMORY_ATTRIB_READ,uid);
    if(buffer){*budget=minimum;*reduced=1;}
    return buffer;
}

static int scene_texture_span419(uint32_t offset,uint32_t len,uint32_t budget,
    uint32_t previous,uint32_t src,uint32_t source_budget){
    return offset<=budget && len<=budget-offset &&
           previous<=source_budget && src<=source_budget-previous;
}
#endif