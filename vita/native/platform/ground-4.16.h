// Optional 5100 terrain. Retain the original UVs, draw groups and fallback.
// The additional pool is released with the current scene. No USER heap growth.
#ifndef GROUND412_TEST
#include <psp2/kernel/sysmem.h>
#endif
static SceUID ground_uid412;
static unsigned char *ground_pixels412;
enum { GROUND_BYTES412=256*256*2, GROUND_CAP412=92 };
static const uint16_t ground_base412[]={204,210,90,62,173,218,214,241,170,87,70,72,88,109,209,147,77,65,47,56,85,103,174,104,49,141,129,211,219,40,101,116,123,158,115,43,154,28,151,110,117,182,162,152,111,61,36,118,336,159,41,102,74,50,66,44,96,92,121,314,97,132,124,133,98,53,54,48,64,79,105,205,194,80,68,84,69,55,82,208,183,108,153,175,169,172,142,134,337,322,273,316};
static const uint16_t ground_pl412[]={39,137,220,237,119,25,16,33,153,72,27,11,31,62,154,29,19,26,61,202,44,46,36,196,87,356};
static void ground_release412(void){
    if(ground_pixels412){gpu_free(ground_uid412);ground_pixels412=NULL;}
}
static int ground_read412(FILE *file,int pl){
    unsigned header[4],hashes[GROUND_CAP412][2];
    const uint16_t *ids=pl?ground_pl412:ground_base412;
    const unsigned n=pl?26u:92u;
    if(fread(header,4,4,file)!=4||memcmp(header,"P2GRD412",8)||
       header[2]!=(pl?414626u:340477u)||header[3]!=n||
       fread(hashes,8,n,file)!=n)return 0;
    for(unsigned i=0;i<n;++i){
        unsigned slot=ids[i];
        if(leaf_side24[slot]!=128||leaf_mask24[slot]||
           leaf_hash24(leaf_base24[slot],32768)!=hashes[i][0])return 0;
    }
    SceKernelFreeMemorySizeInfo mem={0};mem.size=sizeof mem;
    unsigned bytes=GROUND_BYTES412*n;
    if(sceKernelGetFreeMemorySize(&mem)!=0 || mem.size_cdram<(int)(bytes+24u*1024u*1024u))return 0;
    unsigned char *dst=gpu_alloc(SCE_KERNEL_MEMBLOCK_TYPE_USER_CDRAM_RW,bytes,256*1024,SCE_GXM_MEMORY_ATTRIB_READ,&ground_uid412);
    if(!dst)return 0;
    SceGxmTexture variants[GROUND_CAP412];
    for(unsigned i=0;i<n;i++){
        unsigned char *buf=dst+i*GROUND_BYTES412;
        if(fread(rgba,1,GROUND_BYTES412,file)!=GROUND_BYTES412||
           leaf_hash24(rgba,GROUND_BYTES412)!=hashes[i][1]||
           sceGxmTextureInitLinear(variants+i,buf,SCE_GXM_TEXTURE_FORMAT_R5G6B5,256,256,0)<0){
            gpu_free(ground_uid412);return 0;
        }
        memcpy(buf,rgba,GROUND_BYTES412);
    }
    if(fgetc(file)!=EOF||ferror(file)){gpu_free(ground_uid412);return 0;}
    ground_pixels412=dst;
    for(unsigned i=0;i<n;i++){
        unsigned slot=ids[i];
        vita2d_texture *t=tex[slot];
        t->gxm_tex=variants[i];
        vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        sceGxmTextureSetUAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        sceGxmTextureSetVAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
    }
    return 1;
}
static void ground_install412(unsigned bank){
    if(!bank)return;
    FILE *f=fopen(bank==27u?"ux0:data/postal2-vita/pl/ground412.bin":"ux0:data/postal2-vita/ground412.bin","rb");
    int ok=f&&ground_read412(f,bank==27u);
    if(f)fclose(f);
    runtime_console_line(!ok?"GROUND412 original tiles (optional file, integrity or CDRAM)":
        bank==27u?"GROUND412 PL 26x256 CDRAM=3407872":"GROUND412 92x256 CDRAM=12058624");
}

// Greenbelt1 material 114 is a single 4x4 ceiling sheet, including a lamp.
// Bake the tile multiplier into the opaque texels once, excluding the fixture.
// The slot must have no outdoor/unshaded use. No extra pass or texture.
static int office_lamp412(unsigned bank){
    const unsigned m=114;
    if(bank!=141u||leaf_mask24[m]||leaf_side24[m]!=256||
       leaf_hash24(leaf_base24[m],GROUND_BYTES412)!=0xf2278f64u)return 0;
    for(unsigned i=0;i<ng;i++)if(groups[i].mat==m && shade42[i]!=8 && shade42[i]!=9)return 0;
    memcpy(rgba,leaf_base24[m],GROUND_BYTES412);
    uint16_t *p=(uint16_t *)rgba;
    for(unsigned y=0;y<256;y++)for(unsigned x=0;x<256;x++){
        if(x>=64 && x<128 && y>=64 && y<192)continue;
        unsigned v=p[256*y+x];
        unsigned r=((v>>11)*88+127)/255,g=(((v>>5)&63)*69+127)/255,b=((v&31)*51+127)/255;
        p[256*y+x]=(uint16_t)((r<<11)|(g<<5)|b);
    }
    memcpy(leaf_base24[m],rgba,GROUND_BYTES412);
    for(unsigned i=0;i<ng;i++)if(groups[i].mat==m)shade42[i]=0;
    return 1;
}
