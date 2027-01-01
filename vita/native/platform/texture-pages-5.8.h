/* Each GXM texture needs contiguous storage, but the entire map does not.
 * Split only at a texture boundary. Upload and shader formats stay unchanged. */
static uint32_t tile_size58[MAX_TEXTURES];
static unsigned char *tile_data58[MAX_TEXTURES];
static SceUID texture_blocks58[MAX_TEXTURES];
static unsigned block_count58;
static void release_textures58(void){
    while(block_count58)gpu_free(texture_blocks58[--block_count58]);
    memset(tile_data58,0,sizeof tile_data58);
}
static int allocate_range58(unsigned start,unsigned end,uint32_t bytes){
    if(!bytes)return 1;
    SceUID uid;
    unsigned char *data=try_alloc0111(SCE_KERNEL_MEMBLOCK_TYPE_USER_CDRAM_RW,bytes,4096,
                                SCE_GXM_MEMORY_ATTRIB_READ,&uid,end-start<2);
    if(data){
        texture_blocks58[block_count58++]=uid;
        for(unsigned i=start;i<end;i++){tile_data58[i]=data;data+=tile_size58[i]+mip_bytes018[i];}
        return 1;
    }
    if(end-start<2)return 0;
    unsigned mid=start;
    uint32_t left=0;
    do {left+=tile_size58[mid]+mip_bytes018[mid];mid++;} while(mid<end-1 && left<bytes/2);
    return allocate_range58(start,mid,left)&&allocate_range58(mid,end,bytes-left);
}
static int allocate_textures58(unsigned count,uint32_t bytes){
    release_textures58();
    if(!count||count>MAX_TEXTURES)return 0;
    uint32_t total=0;
    for(unsigned i=0;i<count;i++){
        uint32_t len=tile_size58[i];
        if(len!=0 && len!=8192 && len!=16384 && len!=32768 && len!=98304 && len!=131072)return 0;
        unsigned physical=len+mip_bytes018[i];
        if(physical>bytes-total)return 0;
        total+=physical;
    }
    if(total!=bytes || !allocate_range58(0,count,bytes)){
        release_textures58();return 0;
    }
    return 1;
}
