/* Optional P2AL2400 companion. Existing scene data remain usable if this is
   missing. Never reinterpret an old RGB565 slot without verifying its bytes. */
typedef struct { uint32_t slot,side,source,target,offset; } LeafRecord24;
typedef struct { float depth; unsigned index; } LeafBatch24;
_Static_assert(sizeof(LeafRecord24)==20,"P2AL2400 record size");
static unsigned char leaf_mask24[MAX_TEXTURES],alpha_decal018[MAX_TEXTURES];
static unsigned char *leaf_base24[MAX_TEXTURES];
static uint16_t leaf_side24[MAX_TEXTURES];
static LeafRecord24 leaf_table24[MAX_TEXTURES*2];
static LeafBatch24 leaf_batches24[MAX_BATCHES];
/* Keep the old sorting and cutout set (including the umbrella) separate from the plant-only filter. */
static int bank_plants412;
static unsigned char plant412[MAX_TEXTURES];
static int plant_image412(uint32_t hash){
    switch(hash){
    case 0xd3b8d85au: case 0xabb1de4du: case 0x705796deu:
    case 0x9bf3ca7du: case 0x1904c20cu: case 0x88f81e4au:return 1;
    default:return 0;
    }
}
/* Each pair is the verified A4R4G4B4 payload at 256 and 128 pixels.
   The original RGB565 and replacement hashes are checked by leaf_load24.
   A slot number, map name or average green colour cannot identify a plant. */
static unsigned char greenery415[MAX_TEXTURES];
static int vegetation415(uint32_t hash){
    switch(hash){
    case 0xabb1de4du: case 0x1df9bbdau: /* leaves3 */
    case 0xd3b8d85au: case 0x501d996cu: /* leaves666 */
    case 0xe44beabcu: case 0x37e1bff4u: /* pine_timb */
    case 0x9bf3ca7du: case 0xfa3ba92du: /* palm_branch_new */
    case 0x0e46240fu: case 0x35ec005eu: /* palmfranz_timb */
    case 0x705796deu: case 0x9ae54bf3u: /* bush_manicured_NEW */
    case 0x88f81e4au: case 0xb0d87e1cu: /* bush_timb */
    case 0x5fe85ab7u: case 0x3cb5398bu: /* bush-chunk-A */
    case 0x03e4511du: case 0x57991795u: /* shrub */
    case 0x1633af13u: case 0x8f5258ffu: /* shrub_branches */
        return 1;
    default:return 0;
    }
}
static uint32_t plant_tint415(unsigned slot){
    if(daylight48 || (bank_plants412 && plant412[slot]))return 0xff435b79u;
    return greenery415[slot]?0xff879fc3u:0xffffffffu;
}
static void leaf_cutout412(unsigned slot){
    if(!plant412[slot]&&!greenery415[slot])return;
    uint16_t *p=(uint16_t *)leaf_base24[slot];
    const unsigned side=leaf_side24[slot],n=side*side;
    if(plant412[slot])for(unsigned i=0;i<n;i++)
        p[i]=(p[i]&4095u)|((p[i]>>12)>=7?0xf000u:0);
    if(!greenery415[slot])return;
    /* Reuse the map-loading scratch. The source has padded border colours.
       Filter RGB once, preserving coverage and every alpha nibble exactly. */
    memcpy(texture_scratch34,p,2*n);
    const uint16_t *src=texture_scratch34;
    for(unsigned y=0;y<side;y++)for(unsigned x=0;x<side;x++){
        unsigned i=y*side+x, c=src[i],l=src[x?i-1:i],r=src[x+1<side?i+1:i],
            t=src[y?i-side:i],b=src[y+1<side?i+side:i];
        /* Four empty bits between R and B allow addition without carry. */
        unsigned rb=(4*(c&0xf0f)+(l&0xf0f)+(r&0xf0f)+(t&0xf0f)+(b&0xf0f)+0x404)>>3;
        unsigned g=(4*(c&0xf0)+(l&0xf0)+(r&0xf0)+(t&0xf0)+(b&0xf0)+0x40)>>3;
        p[i]=(c&0xf000)|(rb&0xf0f)|(g&0xf0);
    }
}
/* Geometry comes in runs of up to 48 triangles. Split a run where the
   centroids jump to a different plant. Compute once while loading. */
enum { LEAF_PARTS412=4096 };
static Batch parts412[LEAF_PARTS412];
static uint16_t first412[MAX_BATCHES],count412[MAX_BATCHES];
#include "planes-5.7.h"
static void split_plants412(void){
    unsigned used=0;
    memset(count412,0,sizeof count412);
    for(unsigned i=0;i<ng;i++){
        const Batch *b=groups+i;
        if(!plant412[b->mat]||b->n<2||used+b->n>LEAF_PARTS412)continue;
        float limit=plant412[b->mat]==2?800.f:420.f;
        if(dot(b->half,b->half)<limit*limit*.25f)continue;
        unsigned start=0,base=used;
        Vec3 sum={0},anchor={0};
        for(unsigned j=0;j<=b->n;j++){
            Vec3 c={0};
            if(j<b->n){
                const vita2d_texture_vertex *v=face600(b->first+j);
                c=(Vec3){(v[0].x+v[1].x+v[2].x)/3,(v[0].y+v[1].y+v[2].y)/3,(v[0].z+v[1].z+v[2].z)/3};
            }
            Vec3 d={c.x-anchor.x,c.y-anchor.y,c.z-anchor.z};
            if(j>start && (j==b->n||dot(d,d)>limit*limit)){
                float inv=1.f/(j-start);
                parts412[used++]=(Batch){b->first+start,j-start,b->mat,{sum.x*inv,sum.y*inv,sum.z*inv},{0,0,0}};
                start=j;sum=(Vec3){0};
            }
            if(j==start)anchor=c;
            sum.x+=c.x;sum.y+=c.y;sum.z+=c.z;
        }
        if(used==base+1){used=base;continue;}
        first412[i]=base;count412[i]=used-base;
    }
    split_sheets56(used);
}
static uint32_t leaf_hash24(const unsigned char *data,unsigned length){
    uint32_t h=2166136261u;
    for(unsigned i=0;i<length;i++)h=(h^data[i])*16777619u;
    return h;
}
static int leaf_replace24(FILE *f,const LeafRecord24 *rec,unsigned index){
    unsigned len=rec->side*rec->side*2;
    if(fseek(f,rec->offset,SEEK_SET)||fread(rgba,1,len,f)!=len||
       leaf_hash24(rgba,len)!=rec->target)return 0;
    vita2d_texture *t=tex[index];
    SceGxmTexture replacement;
    if(sceGxmTextureInitLinear(&replacement,leaf_base24[index],SCE_GXM_TEXTURE_FORMAT_A4R4G4B4,
            rec->side,rec->side,0)<0)return 0;
    memcpy(leaf_base24[index],rgba,len);
    t->gxm_tex=replacement;
    vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    sceGxmTextureSetUAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
    sceGxmTextureSetVAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
    plant412[index]=rec->target==0xabb1de4du?2:plant_image412(rec->target);
    greenery415[index]=vegetation415(rec->target);
    leaf_mask24[index]=1;
    return 1;
}
static int leaf_load24(FILE *f,const char *map,unsigned faces,unsigned nt,int mixed){
    uint32_t hdr[4],maprow[4]={0};
    if(fread(hdr,4,4,f)!=4||memcmp(hdr,"P2AL2400",8)||hdr[2]<1||hdr[2]>128||
       hdr[3]<16+48*hdr[2]||hdr[3]>256u*1024*1024||fseek(f,0,SEEK_END)||
       ftell(f)!=(long)hdr[3]||fseek(f,16,SEEK_SET))return -1;
    for(unsigned i=0;i<hdr[2];i++){
        char name[33]={0};
        if(fread(name,1,32,f)!=32||fread(maprow,4,4,f)!=4)return -1;
        if(!strcasecmp(name,map))break;
        maprow[2]=0;
    }
    const unsigned start=maprow[2], n=maprow[3];
    if(!start)return -2;
    if(mixed&&(maprow[0]!=faces||maprow[1]!=nt))return -3;
    if(n>MAX_TEXTURES*2||start<16+48*hdr[2]||start>hdr[3]||
       n>(hdr[3]-start)/20||fseek(f,start,SEEK_SET)||fread(leaf_table24,20,n,f)!=n)return -1;
    unsigned relevant=0;
    for(unsigned i=0;i<n;i++){
        const LeafRecord24 *p=leaf_table24+i;
        if((p->side!=128&&p->side!=256)||p->offset<16+48*hdr[2]||
           p->offset>hdr[3]||2*p->side*p->side>hdr[3]-p->offset)return -1;
        if(p->slot==UINT32_MAX){
            if(p->side!=128)return -1;
            if(!mixed)relevant++;
        }else if(mixed){
            if(p->slot>=nt||p->side!=leaf_side24[p->slot])return -3;
            relevant++;
        }
    }
    if(!relevant)return 0;
    int changed=0,skipped=0;
    if(mixed){
        for(unsigned i=0;i<n;i++){
            const LeafRecord24 *p=leaf_table24+i;
            if(p->slot==UINT32_MAX)continue;
            if(!leaf_mask24[p->slot]&&leaf_hash24(leaf_base24[p->slot],p->side*p->side*2)==p->source&&
               leaf_replace24(f,p,p->slot))changed++;
            else skipped++;
        }
    }else{
        /* PVS5 uses a different material order and may repeat one slot. */
        for(unsigned slot=0;slot<nt;slot++){
            uint32_t hash=leaf_hash24(leaf_base24[slot],32768);
            for(unsigned i=0;i<n;i++){
                const LeafRecord24 *p=leaf_table24+i;
                if(p->slot!=UINT32_MAX||p->source!=hash)continue;
                if(leaf_replace24(f,p,slot))changed++;else skipped++;
                break;
            }
        }
    }
    if(skipped)runtime_console_line("Foliage: skipped mismatched texture(s)");
    return changed;
}
static void leaf_apply24(const char *map,unsigned faces,unsigned nt,int mixed){
    bank_plants412=mixed&&faces==340477&&nt==355&&!strcasecmp(map,"greenbelt1");
    memset(leaf_mask24,0,sizeof leaf_mask24);
    memset(plant412,0,sizeof plant412);
    memset(greenery415,0,sizeof greenery415);
    memset(count412,0,sizeof count412);
    FILE *f=campaign27==3?NULL:fopen("ux0:data/postal2-vita/foliage32.bin","rb");
    if(!f)f=fopen(campaign27==3?"ux0:data/postal2-vita/pl/foliage24.bin":"ux0:data/postal2-vita/foliage24.bin","rb");
    if(!f){runtime_console_line("Foliage: missing foliage24.bin, using original surfaces");return;}
    int result=leaf_load24(f,map,faces,nt,mixed);
    fclose(f);
    if(result>0)split_plants412();
    char status[128];
    snprintf(status,sizeof status,"Foliage %.40s PVS%d: %d masked slots%s",
             map,mixed?6:5,result>0?result:0,result<0?" (cache incompatible)":"");
    runtime_console_line(status);
}
static int compare_leaves24(const void *pa,const void *pb){
    const LeafBatch24 *a=pa,*b=pb;
    if(a->depth>b->depth)return -1;
    if(a->depth<b->depth)return 1;
    return (a->index>b->index)-(a->index<b->index);
}
static unsigned leaf_sort416(unsigned n){
    if(!n)return 0;
    unsigned total=n;
    const float *m=_vita2d_ortho_matrix;
    for(unsigned i=0;i<n;i++){
        unsigned k=leaf_batches24[i].index,parts=count412[k];
        if(!parts||total+parts-1>MAX_BATCHES)continue;
        /* Keep the original coarse sort only when the entire box is distant. */
        Vec3 half=groups[k].half;
        float front=leaf_batches24[i].depth-(fabsf(m[3])*half.x+fabsf(m[7])*half.y+fabsf(m[11])*half.z);
        if(front>3000.f && plant412[groups[k].mat])continue;
        for(unsigned j=0;j<parts;j++){
            unsigned t=first412[k]+j;
            Vec3 p=parts412[t].mid;
            float depth=m[3]*p.x+m[7]*p.y+m[11]*p.z+m[15];
            leaf_batches24[j?total++:i]=(LeafBatch24){depth,MAX_BATCHES+t};
        }
    }

    n=total;
    qsort(leaf_batches24,n,sizeof *leaf_batches24,compare_leaves24);
    return total;
}
// Both lists are sorted by forward distance. Keep empty texels transparent
// without writing depth or performing a second sort for dynamic windows.

extern int leaf_indexed94(const vita2d_texture *,SceGxmPrimitiveType,const vita2d_texture_vertex *,size_t,unsigned,const uint16_t *);

/* Owned by scene_draw. No visibility, skinning, or loading job uses it.
   Starts on a 4 KiB boundary. First 256 bytes: one WVP and three colors. */
enum { LEAF_CAP94=65536, LEAF_UNIF94=256 };
static unsigned char *arena94;
static SceUID block94=-1;
static unsigned peak94,free94[4];
static void init_leaf94(void){
    if(block94>=0)return;
    SceUID id=sceKernelAllocMemBlock("P2Leaf94",SCE_KERNEL_MEMBLOCK_TYPE_USER_RW,LEAF_CAP94,NULL);
    if(id<0)return;
    void *base=NULL;
    if(sceKernelGetMemBlockBase(id,&base)<0||!base||((uintptr_t)base&63u)||
       sceGxmMapMemory(base,LEAF_CAP94,SCE_GXM_MEMORY_ATTRIB_READ)<0){
        sceKernelFreeMemBlock(id);return;
    }
    block94=id;arena94=base;
}
static void finish_leaf94(void){
    if(!arena94)return;
    vita2d_wait_rendering_done();
    if(sceGxmUnmapMemory(arena94)<0)return;
    arena94=NULL;
    if(sceKernelFreeMemBlock(block94)>=0)block94=-1;
}
static inline void sample_leaf94(unsigned i){
    unsigned available=vita2d_pool_free_space();
    if(available<free94[i])free94[i]=available;
}

static int fog_boundary94(float depth);
static unsigned mask_saved94,alpha_saved94,low_pool94,bytes94;

static inline const Batch *leaf_batch94(unsigned i){
    unsigned ix=leaf_batches24[i].index;
    return ix<MAX_BATCHES?groups+ix:parts412+(ix-MAX_BATCHES);
}
/* Preserve the sorted primitive sequence including ties. No depth sort of
   our own. Indices address the lowest face in a single allocation. */
typedef struct {unsigned end,first,faces;const uint16_t *idx;} Run94;
static unsigned cut_page017(unsigned group);
static int cut_same017(unsigned a,unsigned b);
static unsigned cut_mesh_tint018(unsigned group);
static int cut_draw017(SceGxmContext *ctx,unsigned group,const Batch *b,Run94 run);
static Run94 leaf_run94(unsigned i,unsigned n,float z,int alpha){
    const Batch *b=leaf_batch94(i);
    Run94 single={i+1,b->first,b->n,vita2d_get_linear_indices()};
    unsigned lo=b->first,hi=lo+b->n,faces=b->n,end=i+1;
    int linear=1;
    for(;end<n;end++){
        float depth=leaf_batches24[end].depth;
        if(alpha&&(!(depth>=z)||fog_boundary94(depth)))break;
        const Batch *next=leaf_batch94(end);
        if(next->mat!=b->mat||faces+next->n>1365)break;
        if(!alpha && !cut_same017(leaf_batches24[i].index,leaf_batches24[end].index))break;
        if(alpha && cut_mesh_tint018(leaf_batches24[i].index)!=cut_mesh_tint018(leaf_batches24[end].index))break;
        unsigned first=next->first,last=first+next->n;
        unsigned low=first<lo?first:lo,high=last>hi?last:hi;
        if(high-low>21845||(nslab600>1&&((low>>FACE_SHIFT600)!=((high-1)>>FACE_SHIFT600))))break;
        if(first!=hi&&(!arena94||bytes94>=LEAF_CAP94)){++low_pool94;break;}
        if(first!=hi)linear=0;
        lo=low;hi=high;faces+=next->n;
    }
    if(end==i+1)return single;
    if(linear)return (Run94){end,lo,faces,single.idx};
    unsigned bytes=faces*3*sizeof(uint16_t);
    unsigned aligned=(bytes+15u)&~15u;
    if(!arena94||aligned>LEAF_CAP94-bytes94){
        ++low_pool94;bytes94=LEAF_CAP94;return single;
    }
    uint16_t *idx=(uint16_t *)(arena94+bytes94);
    bytes94+=aligned;
    if(bytes94>peak94)peak94=bytes94;
    unsigned k=0;
    for(unsigned j=i;j<end;j++){
        const Batch *piece=leaf_batch94(j);
        unsigned base=(piece->first-lo)*3;
        for(unsigned v=0;v<3*piece->n;v++)idx[k++]=(uint16_t)(base+v);
    }
    return (Run94){end,lo,faces,idx};
}
static unsigned leaf_until416(unsigned i,unsigned n,float z,const float *view){
    if(i==n || leaf_batches24[i].depth<z)return i;
    memcpy(_vita2d_ortho_matrix,view,16*sizeof(float));
    do{
        fog_until79b(leaf_batches24[i].depth);
        unsigned ix=leaf_batches24[i].index;
        const Batch *b=ix<MAX_BATCHES?groups+ix:parts412+(ix-MAX_BATCHES);
        unsigned tint018=cut_mesh_tint018(ix);
        // Keep authored mesh lighting when reconstructed. A missing
        // lighting record is not a request for the vegetation/daylight tint.
        if(!tint018)tint018=alpha_decal018[b->mat]?0xffffffffu:plant_tint415(b->mat);
        if(mip_kind018[b->mat]==66||mip_kind018[b->mat]==67){
            const vita2d_texture_vertex *draw=face600(b->first);
            const unsigned count=3*b->n;
            for(unsigned p=0;p<haze_count020;p++){
                if(haze020[p].material!=b->mat)continue;
                tint018=haze020[p].tint;
                float time=scene_clock016();
                if(!isfinite(time))break;
                float u=time*haze020[p].speed[0],v=time*haze020[p].speed[1];
                if(!isfinite(u)||!isfinite(v))break;
                u-=floorf(u);v-=floorf(v);
                unsigned bytes=count*sizeof(*draw);
                vita2d_texture_vertex *shifted=vita2d_pool_free_space()>bytes+256u?
                    vita2d_pool_memalign(bytes,16):NULL;
                if(shifted){
                    memcpy(shifted,draw,bytes);
                    for(unsigned vertex=0;vertex<count;vertex++){
                        shifted[vertex].u+=u;
                        shifted[vertex].v+=v;
                    }
                    draw=shifted;
                }
                break;
            }
            vita2d_draw_array_textured(tex[b->mat],SCE_GXM_PRIMITIVE_TRIANGLES,draw,count,tint018);
            i++;
            continue;
        }
        Run94 run=leaf_run94(i,n,z,1);
        if(run.end>i+1&&leaf_indexed94(tex[b->mat],SCE_GXM_PRIMITIVE_TRIANGLES,face600(run.first),3*run.faces,tint018,run.idx)){
            alpha_saved94+=run.end-i-1;i=run.end;continue;
        }
        vita2d_draw_array_textured(tex[b->mat],SCE_GXM_PRIMITIVE_TRIANGLES,face600(b->first),3*b->n,tint018);
        i++;
    }while(i<n && leaf_batches24[i].depth>=z);
    return i;
}

extern SceGxmFragmentProgram *program79g;
extern const SceGxmProgramParameter *tint79g;
static unsigned char solidMask79g[MAX_TEXTURES];
// True translucency (e.g. tinted glass) stays in the sorted alpha pass.
// Older packed maps have A4 coverage instead of a separate blend enum.
static int binaryMask79g(unsigned i){
    const uint16_t *pix=(const uint16_t*)leaf_base24[i];
    unsigned n=(unsigned)leaf_side24[i]*leaf_side24[i],empty=0,ink=0;
    for(unsigned k=0;k<n;k++){
        unsigned a=pix[k]>>12;
        if(!a)empty=1;
        else if(a==15)ink=1;
        else return 0;
    }
    return empty&&ink;
}
// Opaque texels participate in the same depth and fog tests as the BSP.
// Compact only the remaining, genuinely translucent, unsplit batches.
static unsigned drawMasks79g(unsigned n){
    if(!n||!program79g)return n;
    extern SceGxmVertexProgram *_vita2d_textureVertexProgram;
    extern const SceGxmProgramParameter *_vita2d_textureWvpParam;
    extern int p2_wvp60b(const SceGxmProgramParameter *,int);
    extern int p2_frag60b(const SceGxmProgramParameter *,const float *);
    SceGxmContext *ctx=vita2d_get_context();
    unsigned keep=0,drawn=0,plain017=0,lit017=0;
    /* This pass has one matrix and three possible tints. Use private mapped
       storage only, never retain a GXM ring reservation across draws. */
    void *matrix94=NULL,*tints94[3]={0};
    unsigned keys94[3]={0},used94=0;
    if(arena94){
        void *m=arena94;
        if(m&&sceGxmSetUniformDataF(m,_vita2d_textureWvpParam,0,16,_vita2d_ortho_matrix)>=0)
            matrix94=m;
    }

    sceGxmSetFrontDepthFunc(ctx,SCE_GXM_DEPTH_FUNC_LESS);
    sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_ENABLED);
    for(unsigned i=0;i<n;i++){
        const Batch *b=groups+leaf_batches24[i].index;
        if(solidMask79g[b->mat] && b->n<=1365){
            unsigned group017=leaf_batches24[i].index;
            unsigned color=cut_mesh_tint018(group017);
            if(!color)color=plant_tint415(b->mat);
            float rgba[4]={(color&255)/255.f,((color>>8)&255)/255.f,((color>>16)&255)/255.f,1.f};
            Run94 run=leaf_run94(i,n,0,0);
            if(cut_page017(group017)){
                plain017=0;
                if(cut_draw017(ctx,group017,b,run)){
                    lit017+=run.end-i;drawn+=run.end-i;mask_saved94+=run.end-i-1;
                    i=run.end-1;continue;
                }
            }
            if(!plain017){
                sceGxmSetVertexProgram(ctx,_vita2d_textureVertexProgram);
                sceGxmSetFragmentProgram(ctx,program79g);
                plain017=1;
            }
            unsigned slot=0;
            while(slot<used94&&keys94[slot]!=color)++slot;
            if(slot==used94&&slot<3&&matrix94){
                void *p=arena94+64*(slot+1);
                if(p&&sceGxmSetUniformDataF(p,tint79g,0,4,rgba)>=0){
                    tints94[slot]=p;keys94[slot]=color;++used94;
                }
            }
            if(( (matrix94&&sceGxmSetVertexDefaultUniformBuffer(ctx,matrix94)>=0)||p2_wvp60b(_vita2d_textureWvpParam,1))&&
               ( (slot<used94&&sceGxmSetFragmentDefaultUniformBuffer(ctx,tints94[slot])>=0)||p2_frag60b(tint79g,rgba))){
                sceGxmSetFragmentTexture(ctx,0,&tex[b->mat]->gxm_tex);
                sceGxmSetVertexStream(ctx,0,face600(run.first));
                if(sceGxmDraw(ctx,SCE_GXM_PRIMITIVE_TRIANGLES,SCE_GXM_INDEX_FORMAT_U16,run.idx,3*run.faces)==0){
                    drawn+=run.end-i;mask_saved94+=run.end-i-1;i=run.end-1;continue;
                }
            }
            /* Retry a rejected combined command as the original first draw.
               Subsequent pieces remain in the loop, unsplit and in order. */
            if(run.end>i+1&&p2_wvp60b(_vita2d_textureWvpParam,1)&&p2_frag60b(tint79g,rgba)){
                sceGxmSetFragmentTexture(ctx,0,&tex[b->mat]->gxm_tex);
                sceGxmSetVertexStream(ctx,0,face600(b->first));
                if(sceGxmDraw(ctx,SCE_GXM_PRIMITIVE_TRIANGLES,SCE_GXM_INDEX_FORMAT_U16,vita2d_get_linear_indices(),3*b->n)==0){
                    ++drawn;continue;
                }
            }
        }
        leaf_batches24[keep++]=leaf_batches24[i];
    }
    static int logged;
    if(!logged&&drawn){
        char msg[100];snprintf(msg,sizeof msg,"CUT79G submitted depth=%u sorted=%u input=%u lightmap=%u",drawn,keep,n,lit017);
        runtime_console_line(msg);logged=1;
    }
    return keep;
}
