extern int p2_active75(void);
static int initial_failed75;
/* MONDAY33 */
#include <psp2/ctrl.h>
#include <psp2/appmgr.h>
#include <psp2/display.h>
#include <psp2/kernel/processmgr.h>
#include <psp2/kernel/sysmem.h>
#include <psp2/kernel/threadmgr.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "debugScreen.h"


#include "vita2d.h"
#include "utils.h"
#include "data-root-5.0.h"
#define fopen data_open341
#define remove data_remove341
#define rename data_rename341
enum { MAX_TRIANGLES=600000, MAX_TEXTURES=1024, MAX_BATCHES=16384, MAX_ACTORS=48 };
static const float near_plane=8.0f, far_plane=5100.0f;
typedef struct { float x,y,z; } Vec3;
typedef struct { Vec3 feet; float yaw,pitch; } Camera;
typedef struct { float x,y,z,yaw,radius,height; uint32_t kind,id; float speed; uint32_t model,skin; float scale,pitch,roll; uint32_t head_model,head_skin,head_skin1,flags; const float *bones; uint32_t bone_count,weapon_model,weapon_skin; float weapon_frame[12]; float pickup_scale[3]; float stride79g; const float *head_bones; uint32_t head_bone_count; } SceneActor;
typedef struct { uint32_t status; char title[64]; } SceneErrand;
typedef struct { int32_t health,ammo,day; char item[48]; uint32_t errand_count; SceneErrand errands[12]; } SceneGameplay;
_Static_assert(sizeof(SceneActor)==160 && __builtin_offsetof(SceneActor,head_bones)==152
    && sizeof(SceneGameplay)==880, "Rust snapshot ABI");
static SceneActor actors[MAX_ACTORS];
static SceneGameplay game;
static uint32_t num_actors;
static uint64_t visible;
static int scoped414;
uint64_t scene_visible_mask(void){ return visible; }

static void queue_skin80(void);
void scene_gameplay(const SceneActor *items,uint32_t count,const SceneGameplay *state){
    num_actors=items?(count>MAX_ACTORS?MAX_ACTORS:count):0;
    if(num_actors)memcpy(actors,items,num_actors*sizeof(*actors));
    if(state)game=*state;
    queue_skin80();
}

static float clamp(float x,float a,float b){return x<a?a:x>b?b:x;}
static Vec3 subtract(Vec3 a, Vec3 b)
{
    return (Vec3){a.x - b.x, a.y - b.y, a.z - b.z};
}


static float dot(Vec3 a, Vec3 b)
{
    return a.x * b.x + a.y * b.y + a.z * b.z;
}

extern float _vita2d_ortho_matrix[16];
static float ortho[16];
static unsigned char terrain65[1024];
static unsigned char env57[1024];
static vita2d_texture *tex[1024], *target[4];
static vita2d_texture_vertex *verts;
typedef struct { unsigned first,n,mat; Vec3 mid,half; } Batch;
static Batch *groups;
static unsigned ng;

extern PsvDebugScreenFont psvDebugScreenFont;
extern void runtime_console_line(const char *);
extern void release_debug(void);
static int mode=3,ready,campaign27,second_week600;
#define SCENE_DIR27 (campaign27==3?"ux0:data/postal2-vita/pl/scene21":"ux0:data/postal2-vita/scene21")
// Index 3 is stored by legacy settings and used by pause/loading previews.
static const int width22[]={960,960,960,960},height22[]={544,544,544,544};

static uint64_t notice_until;
static char notice[192], map_name[49];
static int panel_open;
static uint32_t texture_bytes;
enum { FACE_SHIFT600=16, FACES600=1u<<FACE_SHIFT600,
       SLABS600=(MAX_TRIANGLES+FACES600-1)/FACES600 };
static vita2d_texture_vertex *slab600[SLABS600];
static SceUID vmem600[SLABS600];
static unsigned nslab600;
static inline vita2d_texture_vertex *face600(unsigned face){
    if(nslab600<=1)return verts+3*face;
    return slab600[face>>FACE_SHIFT600]+3*(face&(FACES600-1u));
}
static void free_vertices600(void){
    while(nslab600){
        unsigned i=--nslab600;
        gpu_free(vmem600[i]);
        slab600[i]=NULL;
    }
    verts=NULL;
}
extern void *try_alloc0111(SceKernelMemBlockType,unsigned,unsigned,unsigned,SceUID *,int);
static int alloc_vertices600(unsigned count,unsigned extra){
    if(!count||count>MAX_TRIANGLES)return 0;
    // Legacy clipping requires a single contiguous append area.
    unsigned left=count+extra;
    int split=!extra&&count>4u*FACES600;
    while(left){
        unsigned take=split&&left>FACES600?FACES600:left;
        void *block=try_alloc0111(SCE_KERNEL_MEMBLOCK_TYPE_USER_CDRAM_RW,
            take*3u*sizeof(*verts),4,SCE_GXM_MEMORY_ATTRIB_READ,&vmem600[nslab600],extra||split||nslab600||count<=FACES600);
        if(!block){
            if(!extra&&!split&&!nslab600&&count>FACES600){split=1;continue;}
            free_vertices600();
            return 0;
        }
        slab600[nslab600++]=block;
        left-=take;
    }
    verts=slab600[0];
    return 1;
}
static char scene_failure58[112];
void scene_error58(const char *text){
    snprintf(scene_failure58,sizeof scene_failure58,"%.100s",text);
}
#include "mip018-scene.h"
#include "texture-pages-5.8.h"
static uint16_t texture_scratch34[65536];
static inline int brightness0111(unsigned x){
    return (int)(2u*((x>>11)+((x>>5)&63u)+(x&31u)));
}
static int peaks0111(uint16_t *dst,uint16_t *scratch,unsigned n){
    if(n!=128 && n!=256)return 0;
    unsigned sharp=0;
    // Stagger the sampling grid to avoid phase-locking to rows of bricks.
    for(unsigned y=1;y<n-1;y+=n/16){
        for(unsigned x=1+(y*3u%(n/16));x<n-1;x+=n/16){
            unsigned k=y*n+x;
            int c=brightness0111(dst[k]);
            int d=4*c-brightness0111(dst[k-n])-brightness0111(dst[k+n])
                    -brightness0111(dst[k-1])-brightness0111(dst[k+1]);
            sharp+=abs(d)>84;
        }
    }
    if(sharp<15)return 0;
    memcpy(scratch,dst,n*n*2u);
    for(unsigned y=1;y+1<n;y++){
        for(unsigned i=y*n+1;i<(y+1)*n-1;i++){
            unsigned v=scratch[i],a=scratch[i-1],b=scratch[i+1],d=scratch[i-n],e=scratch[i+n];
            int delta=4*brightness0111(v)-brightness0111(a)-brightness0111(b)
                      -brightness0111(d)-brightness0111(e);
            if(abs(delta)<48)continue;
            // Keep half of the source texel and 1/8 from each neighbour.
            unsigned rb=4u*(v&0xf81fu)+(a&0xf81fu)+(b&0xf81fu)+(d&0xf81fu)+(e&0xf81fu);
            unsigned g=4u*(v&0x07e0u)+(a&0x07e0u)+(b&0x07e0u)+(d&0x07e0u)+(e&0x07e0u);
            dst[i]=(uint16_t)((((rb+0x2004u)>>3)&0xf81fu)|(((g+128u)>>3)&0x07e0u));
        }
    }
    return 1;
}

static unsigned char *const rgba=(unsigned char *)texture_scratch34;
static uint64_t previous,started;
static unsigned frames,fps;
static vita2d_texture atlas[MAX_TEXTURES];
typedef struct {vita2d_texture_vertex v[3]; uint32_t mat;} Record;
_Static_assert(sizeof(Record)==64,"PVS4");
static Record block[256];


#include "scene-stream-5.7.h"
#include "flow016.h"
static unsigned daylight48,road_map48;
static void fog_until79b(float depth);
#include "realboard-8.2.c"

static unsigned horizon_bsp412;
// PVS tags 66/67: an eight-bit white alpha mask or an earlier mask reference.
typedef struct { unsigned material, tint; float speed[2]; } Haze020;
static Haze020 haze020[8];
static unsigned haze_count020;
#include "foliage-5.7.c"
#include "scenery-4.16.c"
#include "soften-4.16.h"
/* One conservative bound per eight consecutive batches. Inflate by a unit to
   cover rounding while re-centering. Geometry never moves when switches flip. */
enum { BLOCK45=8 };
// Far geometry is restricted to the map's static world partition.

static unsigned char landscape412[1024];
typedef struct { Vec3 mid,half; } Bounds45;
static Bounds45 bounds45[(MAX_BATCHES+BLOCK45-1)/BLOCK45];
static unsigned generation414;
static unsigned envn80,normaln80;
static uint16_t envgroups80[MAX_BATCHES];
static struct { Vec3 n;float norm; } normals80[4096];
static unsigned normalbase80[MAX_BATCHES];
static void bounds_level45(void){
    envn80=normaln80=0;
    for(unsigned i=0;i<ng;i++){
        const Batch *g=groups+i;
        if(g->mat>=1024||!env57[g->mat])continue;
        envgroups80[envn80++]=(uint16_t)i;
        normalbase80[i]=~0u;
        if(switch_count41||g->n>4096-normaln80)continue;
        normalbase80[i]=normaln80;
        for(unsigned j=0;j<g->n;j++){
            vita2d_texture_vertex *v=face600(g->first+j);
            Vec3 a={v[1].x-v[0].x,v[1].y-v[0].y,v[1].z-v[0].z},b={v[2].x-v[0].x,v[2].y-v[0].y,v[2].z-v[0].z};
            Vec3 n={a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};
            normals80[normaln80].n=n;normals80[normaln80++].norm=dot(n,n);
        }
    }
    ++generation414;
    for(unsigned i=0;i<ng;i+=BLOCK45){
        Vec3 lo={INFINITY,INFINITY,INFINITY},hi={-INFINITY,-INFINITY,-INFINITY};
        for(unsigned j=i;j<ng && j<i+BLOCK45;j++){
            Vec3 p=groups[j].mid,h=groups[j].half;
            lo.x=fminf(lo.x,p.x-h.x);lo.y=fminf(lo.y,p.y-h.y);lo.z=fminf(lo.z,p.z-h.z);
            hi.x=fmaxf(hi.x,p.x+h.x);hi.y=fmaxf(hi.y,p.y+h.y);hi.z=fmaxf(hi.z,p.z+h.z);
        }
        Vec3 m={(hi.x+lo.x)*.5f,(hi.y+lo.y)*.5f,(hi.z+lo.z)*.5f};
        bounds45[i/BLOCK45]=(Bounds45){m,{hi.x-m.x+1,hi.y-m.y+1,hi.z-m.z+1}};
    }
}
/* suburbs-1, PVS6 only. Keep the tunnel walls separate from two unrelated
   buildings sharing slot 2. Lamps (slot 502) occur as 10 meshes of 144 faces.
   Classify once in the cached read buffer, never read back the GPU vertices. */
#include "store-4.16.h"
#include "bunker-4.19.h"
static unsigned bunker45(const Record *r){
    unsigned room=store416(r);
    if(room)return room;
    if(r->mat==502)return 2;
    if(r->mat==26||r->mat==33||r->mat==43||r->mat==50||r->mat==490)return 1;
    if(r->mat!=2&&r->mat!=30&&r->mat!=36&&r->mat!=59)return 0;
    const vita2d_texture_vertex *v=r->v;
    /* 5100 Light78 and Light138. Test all three vertices so a large
       adjacent wall cannot inherit the red light of the shaft or doorway. */
    if(r->mat==2){
        int shaft=1,door=1;
        for(unsigned j=0;j<3;j++){
            const vita2d_texture_vertex a=v[j];
            shaft &= a.x>=-1024 && a.x<=-512 && a.y>=-2176 && a.y<=-1512 && a.z>=-8072 && a.z<=-7584;
            door &= a.x>=-7792 && a.x<=-7416 && a.y>=-3744 && a.y<=-2928 && a.z>=-4688 && a.z<=-4256;
        }
        if(shaft||door||bunker_lamp419(r))return 3;
    }
    if(r->mat==2)return v[0].x+v[1].x+v[2].x<3000 && v[0].y+v[1].y+v[2].y> -16500;
    return v[0].z+v[1].z+v[2].z< -16500;
}
/* Keep the staff room together in each 256-record read. Stable partition
   within one opaque material only. Never cross the BSP/mesh boundary or
   move any panel, switch, leaf, clipped terrain or road-label material. */
static void room_order410(Record *v,unsigned n){
    unsigned first=0;
    for(unsigned i=0;i<n;i++){
        if(!i || v[i].mat!=v[i-1].mat)first=i;
        if(bunker45(v+i)<4)continue;
        if(first<i){
            Record saved=v[i];
            memmove(v+first+1,v+first,(i-first)*sizeof(*v));
            v[first]=saved;
        }
        ++first;
    }
}
static unsigned char zone45[MAX_BATCHES];
static void bunker_light45(void){
    /* 5100 Light83, 78 (coincident with 49), 81, 112, 136, 134, 128, 77,
       125 and 138. Hue 255 / saturation 127. The tint approximates bounce,
       not the original lightmap. Keep repeated props at one ambient level. */
    for(unsigned i=0;i<ng;i++){
        const Batch *b=groups+i;
        if(!zone45[i]||leaf_mask24[b->mat])continue;
        if(zone45[i]>=7){
            if(daylight48)shade42[i]=zone45[i]==9?9:zone45[i]-6;
            continue;
        }
        if(zone45[i]>=4){if(daylight48)shade42[i]=zone45[i]+2;continue;}
        if(zone45[i]==2){shade42[i]=5;continue;}
        if(zone45[i]==3){shade42[i]=4;continue;}
        shade42[i]=3;
        /* A lamp near the centre of a broad group lit unrelated triangles
           across the room. Keep those walls at ambient, preserve small pools. */
        if(b->mat!=2 || b->half.x>520.f || b->half.y>520.f || b->half.z>520.f)continue;
        for(unsigned j=0;j<sizeof bunker_lamps419/sizeof *bunker_lamps419;j++){
            Vec3 d=subtract(b->mid,bunker_lamps419[j]);
            if(dot(d,d)<520.f*520.f){shade42[i]=4;break;}
        }
    }
}

#include "indoor-4.16.h"
#include "lighting-5.7.h"
static int target_ready22(int i){
    if(i!=3)return 0;
    if(!target[i]){
        target[i]=vita2d_create_empty_texture_rendertarget(width22[i],height22[i],SCE_GXM_TEXTURE_FORMAT_A8B8G8R8);
        if(!target[i]||!target[i]->gxm_rtgt)return 0;
        char line[56];snprintf(line,sizeof line,"Render target %d x %d",width22[i],height22[i]);runtime_console_line(line);
        vita2d_texture_set_filters(target[i],SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    }
    return target[i]&&target[i]->gxm_rtgt;
}
static void progress_frame33(int value);
#include "bank-4.16.h"
#include "church-4.16.h"
#include "vince-4.16.h"
#include "neighborhood-4.16.h"
#include "ground-4.16.h"
#include "photos-8.2.h"
#include "tex-4.16.h"
#include "texture-budget-4.19.h"
#include "terrain-render0112.h"
static const char *prepare_level42(Source500 *file,const char *map,Cover42 **scratch){
    uint32_t h[7];
    if(!header(file,h))return "Invalid scene size, format or capacity";
    
    unsigned count=h[1], nt=h[6];
    int packed=!memcmp(h,"PVS5",4);
    int mixed=!memcmp(h,"PVS6",4)||!memcmp(h,"PVS7",4)||!memcmp(h,"PVS8",4);
    scenery_release33();
    free_vertices600();
    release_light_scene017();
    terrain_release0112();
    release_textures58();
    photos_free415();
    ground_release412();
    int basement=0&&mixed && count==310796 && h[5]==76612 && nt==544 && !strcasecmp(map,"suburbs-1");
    const unsigned bank=0&&mixed && count==340477 && h[5]==32054 && nt==355 && !strcasecmp(map,"greenbelt1") ? 141u :
                        0 && mixed && count==414626 && h[5]==34679 && nt==427 && !strcasecmp(map,"pl-greenbelt1") ? 27u : 0u;
    const unsigned church=0&&mixed && count==240746 && h[5]==21511 && nt==235 && !strcasecmp(map,"church") ? 75u :
                          0 && mixed && count==502276 && h[5]==20796 && nt==245 && !strcasecmp(map,"pl-church") ? 18u : 0u;
    const int vhouse=0&&mixed && count==179081 && h[5]==48455 && nt==343 && !strcasecmp(map,"vinceshouse");
    const int neighborhood=0&&basement || (0 && mixed && count==540726 && h[5]==66762 && nt==422 && !strcasecmp(map,"pl-suburbs-1"));
    unsigned churchused411=0,vused411=0;
    unsigned fragments=0,store45=0,sewer411=0,stair411=0,extra411[5]={0};
    horizon_bsp412=mixed?h[5]:0;
    memset(landscape412,0,sizeof landscape412);
    if(bank){
        unsigned n=bank==27u?26u:92u;
        const uint16_t *list=bank==27u?ground_pl412:ground_base412;
        for(unsigned j=0;j<n;j++)landscape412[list[j]]=1;
    }
    unsigned reserve411=basement?448:bank==141u?192+BANK_EXTRA411:bank?64+BANK_EXTRA411:(church || vhouse)?32:0;
    if(!alloc_vertices600(count,reserve411))return "Scene vertex allocation failed";
    if(nslab600>1){
        char note600[90];
        snprintf(note600,sizeof note600,"VERTEX600 triangles=%u slabs=%u",count,nslab600);
        runtime_console_line(note600);
    }
    const uint32_t budget416=texture_bytes;
    const unsigned base_scene018=(count+reserve411)*60u+budget416;
    unsigned light_bytes018=0;
    for(unsigned i=0;i<light_header017.pages;i++)
        light_bytes018+=light_header017.page[i].width*light_header017.page[i].height/2u;
    light_bytes018=(light_bytes018+MIP_CDRAM018-1u)&~(MIP_CDRAM018-1u);
    light_bytes018+=(12u*light_header017.faces+4095u)&~4095u;
    const unsigned used_scene018=base_scene018+light_bytes018;
    const unsigned scene_limit018=46u*1024u*1024u;
    const unsigned mip_room018=used_scene018<scene_limit018?scene_limit018-used_scene018:0;
    memset(mip_risk018,0,sizeof mip_risk018);
    memset(mip_broad0111,0,sizeof mip_broad0111);
    if(mip_room018){
        // The stream is material-sorted. Sparse groups of faces estimate
        // texture density without geometry storage or moving cursor500.
        const unsigned span=count<128?count:128;
        const unsigned samples=count<4096?(count+span-1)/span:32;
        for(unsigned sample=0;sample<samples;sample++){
            const unsigned face=samples<2?0:(count-span)*sample/(samples-1);
            if(!direct_read53d(file,28u+64u*face,block,span*sizeof(Record)))break;
            for(unsigned j=0;j<span;j++){
                unsigned mat=block[j].mat&65535u;
                if(mat<nt)mip_observe018(mat,block[j].v,tile_size58[mat]);
            }
        }
    }
    unsigned mip_reserved018=mip_plan018(nt,tile_size58,mip_room018);
    int allocated58=allocate_textures58(nt,budget416+mip_reserved018);
    int mip_fallback018=0;
    if(!allocated58 && mip_reserved018){
        memset(mip_bytes018,0,sizeof mip_bytes018);
        mip_reserved018=0;
        mip_fallback018=1;
        allocated58=allocate_textures58(nt,budget416);
    }
    char memory419[122];
    snprintf(memory419,sizeof memory419,"TEXTURE58 %.48s vertices=%u textures=%u requested=%u blocks=%u",
        map,(unsigned)((count+reserve411)*3*sizeof(*verts)),nt,budget416,block_count58);
    runtime_console_line(memory419);
    if(!allocated58)return "Scene texture allocation failed";
    if(!groups)groups=calloc(MAX_BATCHES,sizeof(Batch));
    if(!groups)return "Scene batch allocation failed";
    scenery_load33(map,nt);
    if(mixed&&h[5]&&strcasecmp(map,"intro"))*scratch=calloc(1,sizeof(Cover42));
    ng=0; memset(groups,0,MAX_BATCHES*sizeof(*groups));
    Batch *b=NULL;
    unsigned previous_switch41=0,previous_zone45=0,previous_lm517=0;
    unsigned light_count017=0;
    unsigned light_sum017[3]={0};
    memset(light_hits017,0,sizeof light_hits017);
    memset(terrain65,0,sizeof terrain65);
    memset(illum57,0,sizeof illum57);
    Vec3 lo={0},hi={0};
    for(unsigned base=0;base<count;base+=256){
        unsigned n=count-base<256?count-base:256;
        if(read_scene21(block,sizeof(Record),n)!=n)return "Geometry read failed";
        // Original indices must be resolved before room_order410 reorders the block.
        if(neighborhood && base<h[5]){
            for(unsigned k=0;k<n && base+k<h[5];k++)
                neighborhood411(block+k,base+k,count,h[5],nt);
        }
        if(basement){
            unsigned bsp=base>=h[5]?0:h[5]-base<n?h[5]-base:n;
            room_order410(block,bsp);
            room_order410(block+bsp,n-bsp);
        }
        progress_frame33(46+(int)((base+n)*22/count));
        for(unsigned j=0;j<n;j++){
            Record *r=block+j;
            unsigned lm517=r->mat>>16;
            r->mat&=0xffffu;
            if(lm517==0x4000 && r->mat<1024 && base+j<h[5]){
                terrain65[r->mat]=1;lm517=0;
            }
            const unsigned light_page=(lm517&0xc000u)==0xc000u?(lm517>>9)&31u:0;
            const unsigned light_key=light_page?lm517&~511u:lm517;
            if(r->mat>=nt || (lm517 && (lm517&0xfe00u)!=0x8000u && (lm517&0xfe00u)!=0xa000u && !light_page)
               || (light_page && (light_page>light_header017.pages || base+j>=h[5] || light_count017>=light_header017.faces)))
                return "Material index error";
            if(*scratch&&base+j<h[5])ceiling42(*scratch,r,vhouse);
            if(basement && r->mat==125 && base+j<h[5] && r->v[0].x>=-7466 && r->v[0].x<=-6901 &&
               r->v[0].y>=-3075 && r->v[0].y<=-2341){
                TV42 exterior[128];
                unsigned parts=basement42(r,exterior);
                if(parts!=UINT32_MAX && fragments+parts<=192){
                    memcpy(verts+3*(count+fragments),exterior,parts*3*sizeof(*verts));
                    fragments+=parts;
                    r->v[1]=r->v[2]=r->v[0];
                }
            }
            if(basement && base+j<h[5] && r->mat==186)storeclip45(r,count,&store45);
            if(bank && base+j<h[5] && r->mat==bank)bankclip411(r,count,&sewer411);
            if(bank==141u && base+j<h[5] && r->mat==47)bankstairs411(r,count,&stair411);
            if(bank && base+j<h[5])bankextra411(r,count,bank,extra411);
            if(church && base+j<h[5] && r->mat==church)churchclip411(r,count,&churchused411);
            if(vhouse && base+j<h[5])vince411(r,count,base+j,&vused411);
            if(panels33 && base+j>=h[5])scenery_panel33(r);
            unsigned alt41=face_count41 && base+j<h[5]?switch_slot41(r):0;
            unsigned zone=basement?bunker45(r):0;
            if(!b || (nslab600>1 && ((base+j)&(FACES600-1u))==0) || previous_lm517!=light_key || previous_zone45!=zone || b->n==48 || b->mat!=r->mat || previous_switch41!=alt41){
                previous_switch41=alt41;
                if(ng==MAX_BATCHES)return "Batch limit";
                if(alt41 && switch_count41<1024)switches41[switch_count41++]=(SwitchBatch41){ng,r->mat,alt41};
                zone45[ng]=previous_zone45=zone;
                light_first017[ng]=(uint16_t)light_count017;
                light_sum017[0]=light_sum017[1]=light_sum017[2]=0;
                previous_lm517=light_key;
                illum57[ng]=lm517;
                b=&groups[ng++]; b->first=base+j; b->mat=r->mat;
                lo=hi=(Vec3){r->v[0].x,r->v[0].y,r->v[0].z};
            }
            memcpy(face600(base+j),r->v,sizeof r->v);
            for(int k=0;k<3;k++){
                vita2d_texture_vertex p=r->v[k];
                lo.x=fminf(lo.x,p.x);lo.y=fminf(lo.y,p.y);lo.z=fminf(lo.z,p.z);
                hi.x=fmaxf(hi.x,p.x);hi.y=fmaxf(hi.y,p.y);hi.z=fmaxf(hi.z,p.z);
            }
            b->n++;
            if(light_page){
                light_count017++;
                light_hits017[light_page-1]++;
                unsigned tint=0;
                for(unsigned channel=0;channel<3;channel++){
                    light_sum017[channel]+=(lm517>>(3*channel))&7u;
                    tint|=((light_sum017[channel]+b->n/2)/b->n)<<(3*channel);
                }
                illum57[ng-1]=light_key|tint;
            }
            b->mid=(Vec3){(lo.x+hi.x)/2,(lo.y+hi.y)/2,(lo.z+hi.z)/2};
            b->half=subtract(hi,b->mid);
        }
    }
    if(light_count017!=light_header017.faces)return "Light coordinate count mismatch";
    if(fragments){
        if(ng==MAX_BATCHES)return "Basement batch limit";
        zone45[ng]=0;
        groups[ng++]=(Batch){count,fragments,125,{-7184,-2708,-3600},{320,400,1200}};
    }
    if(store45){
        if(ng==MAX_BATCHES)return "Store batch limit";
        zone45[ng]=0;
        groups[ng++]=(Batch){count+192,store45,186,{-7040,-3520,-3600},{240,760,1200}};
    }
    if(sewer411){
        if(ng==MAX_BATCHES)return "Sewer batch limit";
        zone45[ng]=0;
        groups[ng++]=(Batch){count,sewer411,bank,{-3500,-2230,-1910},{320,128,480}};
    }
    if(stair411){
        if(ng==MAX_BATCHES)return "Bank ceiling batch limit";
        zone45[ng]=0;
        groups[ng++]=(Batch){count+64,stair411,47,{-700,-3960,-850},{800,120,480}};
    }
    if(bank && !bankgroups411(count,bank,extra411))return "Interior batch limit";
    if(churchused411){
        if(ng==MAX_BATCHES)return "Church batch limit";
        zone45[ng]=0;
        groups[ng++]=(Batch){count,churchused411,church,{-8010,9338,-1560},{100,300,16}};
    }
    if(vused411){
        if(ng==MAX_BATCHES)return "VincesHouse batch limit";
        zone45[ng]=0;
        groups[ng++]=(Batch){count,vused411,202,{4370,380,320},{150,80,50}};
    }
    uint32_t offset=0,source416=0;
    memset(leaf_mask24,0,sizeof leaf_mask24);
    memset(plant412,0,sizeof plant412);
    memset(greenery415,0,sizeof greenery415);
    memset(count412,0,sizeof count412);
    bank_plants412=0;
    nflow016=0;memset(flow_idx016,0,sizeof flow_idx016);
    haze_count020=0;
    unsigned cutouts54=0,plants54=0;
    for(unsigned i=0;i<nt;i++){
        vita2d_texture *t=tex[i]=atlas+i;
        uint32_t edge=128;
        if(mixed && (read_scene21(&edge,4,1)!=1 || !valid_edge54(edge)))return "Invalid texture size";
        const unsigned flow=(edge>>16)==16,alias=(edge>>16)==67,haze=(edge>>16)==66||alias;
        unsigned type54=edge>>16;edge&=65535;env57[i]=(type54&8)!=0;
        alpha_decal018[i]=(type54==33||haze);type54=haze?1u:type54&7;
        leaf_mask24[i]=(type54&1u)!=0;
        plant412[i]=type54>>1;
        greenery415[i]=plant412[i]!=0;
        cutouts54+=leaf_mask24[i];plants54+=greenery415[i];
        uint32_t len=alias?0:haze?16384:edge*edge*2+flow*65536u;
        if(len!=tile_size58[i]||(!alias&&(!tile_data58[i]||
            !scene_texture_span419(offset,len,budget416,source416,len,texture_bytes))))return "Invalid texture span";
        source416+=len;
        uint16_t *buf=(uint16_t*)tile_data58[i];
        leaf_base24[i]=(unsigned char *)buf;leaf_side24[i]=(uint16_t)edge;
        offset+=len;
        if(haze){
            uint32_t original=i,tint;
            float speed[2];
            if(alias){
                if(read_scene21(&original,4,1)!=1||original>=i||mip_kind018[original]!=66)
                    return "Invalid panned alpha source";
            }else if(read_scene21(buf,1,len)!=len)return "Texture read failed";
            if(haze_count020>=sizeof haze020/sizeof *haze020 ||
               read_scene21(&tint,4,1)!=1 || read_scene21(speed,1,sizeof speed)!=sizeof speed ||
               !isfinite(speed[0])||!isfinite(speed[1])||fabsf(speed[0])>1024.f||fabsf(speed[1])>1024.f)
                return "Invalid panned alpha tile";
            haze020[haze_count020++]=(Haze020){i,tint,{speed[0],speed[1]}};
            if(alias){
                *t=*tex[original];
                leaf_base24[i]=leaf_base24[original];
                progress_frame33(68+(int)((i+1)*25/nt));
                continue;
            }
        }else if(packed||mixed){
            if(read_scene21(buf,1,len)!=len)return "Texture read failed";
            if(flow){
                float params[2][8];
                if(read_scene21(params,1,sizeof params)!=sizeof params)return "Truncated layer motion";
                flow_layers016(i,buf,params);
            }
        }else{
            if(read_scene21(rgba,1,65536)!=65536)return "Textures read failed";
            for(unsigned k=0;k<16384;k++){
                const unsigned char *p=rgba+4*k;
                buf[k]=((p[0]>>3)<<11)|((p[1]>>2)<<5)|(p[2]>>3);
            }
        }
        SceGxmTextureFormat format=haze?SCE_GXM_TEXTURE_FORMAT_U8_R111:
            type54?SCE_GXM_TEXTURE_FORMAT_A4R4G4B4:SCE_GXM_TEXTURE_FORMAT_R5G6B5;
        if(sceGxmTextureInitLinear(&t->gxm_tex,buf,format,edge,edge,0)<0)return "Texture init failed";
        vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        sceGxmTextureSetUAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        sceGxmTextureSetVAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        progress_frame33(68+(int)((i+1)*25/nt));
    }
#if P2_DEV29
    if(nflow016)runtime_console_line(modulate016?"FLOW016 loaded animated product":"FLOW016 using static fallback");
#endif
    if(offset!=budget416 || source416!=texture_bytes)return "Texture size mismatch";
    int base_light600=campaign27!=3 || strncasecmp(map,"pl-",3)!=0;
    road_map48=base_light600 && basement;
    daylight48=base_light600 && mixed && (basement || !strcasecmp(map,"intro") || !strcasecmp(map,"suburbs-3"));
    unsigned solid79g=0;
    for(unsigned i=0;i<nt;i++){
        solidMask79g[i]=leaf_mask24[i] && !env57[i] && !alpha_decal018[i] &&
            (plant412[i] || binaryMask79g(i));
        solid79g+=solidMask79g[i];
    }
    if(cutouts54)split_plants412();
    char info54[128];
    snprintf(info54,sizeof info54,"LEAF54 %.48s cutouts=%u plants=%u direct A4R4G4B4",map,cutouts54,plants54);
    runtime_console_line(info54);
    snprintf(info54,sizeof info54,"CUT79G shader=%d depth=%u blend=%u",program79g!=NULL,solid79g,cutouts54-solid79g);
    runtime_console_line(info54);
    scenery_masks33();
    shade_level42(vhouse?NULL:*scratch,h[5]); // Preserve 4.11 draw boundaries on VincesHouse.
    if(basement)bunker_light45();
    indoor412(*scratch);
    planar61(h[5]);
    prepare_lights57(*scratch);
    if(!bank)landscape_materials415();
    bounds_level45();
    free(*scratch);*scratch=NULL;
    ground_install412(bank);
    photos_load415(map);
    int lamp412=office_lamp412(bank);
    if(lamp412)runtime_console_line("LIGHT412 Greenbelt1 fixture 114");
    // Base materials only. Extra panel slots, weapons, overlays and UI are separate.
    uint64_t start34=sceKernelGetProcessTimeWide();
    unsigned leaves34=0,materials34=0;
    for(unsigned i=0;i<nt;i++){
        if(lamp412 && i==114)continue;
        if(leaf_mask24[i]){leaves34++;continue;} // Already filtered with alpha coverage and RGB bleed.
        if(mip_kind018[i]==0 && !terrain65[i] && !mip_bytes018[i] &&
            peaks0111((uint16_t*)leaf_base24[i],texture_scratch34,leaf_side24[i])){
            ++materials34;
            continue;
        }
        if(soften34((uint16_t*)leaf_base24[i],texture_scratch34,leaf_side24[i],leaf_mask24[i])){
            if(leaf_mask24[i])leaves34++;else materials34++;
        }

    }
    char smoothing34[112];
    snprintf(smoothing34,sizeof smoothing34,"SOFT34 %.40s leaves=%u materials=%u us=%u",
        map,leaves34,materials34,(unsigned)(sceKernelGetProcessTimeWide()-start34));
    runtime_console_line(smoothing34);
    unsigned mip_opaque018=0,mip_mask018=0,mip_blend018=0,mip_levels_max018=0,mip_repeat018=0;
    const uint64_t mip_start018=sceKernelGetProcessTimeWide();
    for(unsigned i=0;i<nt;i++){
        if(!mip_bytes018[i] || (lamp412 && i==114))continue;
        unsigned side=leaf_side24[i];
        if(side!=64 && side!=128 && side!=256)continue;
        unsigned levels=mip_levels018[i];
        if(!mip_install018(&tex[i]->gxm_tex,(uint16_t *)leaf_base24[i],side,levels,leaf_mask24[i],solidMask79g[i]))continue;
        if(!leaf_mask24[i])mip_opaque018++;
        else if(solidMask79g[i])mip_mask018++;
        else mip_blend018++;
        if(mip_levels_max018<levels)mip_levels_max018=levels;
        mip_repeat018+=mip_risk018[i]>=2;
    }
#if P2_DEV29
    char mip_log018[160];
    snprintf(mip_log018,sizeof mip_log018,"MIP018 %.40s opaque=%u mask=%u blend=%u levels=%u repeat=%u bytes=%u fallback=%d us=%u",
             map,mip_opaque018,mip_mask018,mip_blend018,mip_levels_max018,mip_repeat018,mip_reserved018,mip_fallback018,
             (unsigned)(sceKernelGetProcessTimeWide()-mip_start018));
    runtime_console_line(mip_log018);
#else
    (void)mip_opaque018;(void)mip_mask018;(void)mip_blend018;(void)mip_start018;(void)mip_fallback018;
    (void)mip_levels_max018;(void)mip_repeat018;
#endif
    if(!target_ready22(3))return "960 x 544 render target unavailable";
    unsigned gpu_light017=load_light_scene017(file,base_scene018+mip_reserved018);
    terrain_open_scene0112(file,nt,base_scene018+mip_reserved018+light_resident017);
#if P2_DEV29
    if(light_header017.faces){
        char info017[112];
        snprintf(info017,sizeof info017,"LIGHT017 GPU=%u/%u faces=%u bytes=%u groups=%u",
            gpu_light017,light_header017.pages,light_count017,(unsigned)light_resident017,ng);
        runtime_console_line(info017);
    }
#else
    (void)gpu_light017;
#endif
    return NULL;
}

static const char *prepare(Source500 *file,const char *map){
    Cover42 *scratch=NULL;
    const char *err=prepare_level42(file,map,&scratch);
    free(scratch); // also covers early I/O or allocation errors
    if(err)shade_level42(NULL,0);
    return err;
}

// The scene and its scaled presentation share one frame arena. Never recycle
// vertices while the GPU might read them. The next frame synchronizes once.
static uint32_t scene_wait25,submit25,ui25,seen25,draws25,faces25;
static int paired25;
static void begin(vita2d_texture *t,int w,int h,unsigned color)
{
    unsigned flags=0;
    if(t) {
        vita2d_pool_reset();
        flags=SCE_GXM_SCENE_FRAGMENT_SET_DEPENDENCY;
        paired25=1;
    } else if(paired25) {
        flags=SCE_GXM_SCENE_VERTEX_WAIT_FOR_DEPENDENCY;
        paired25=0;
    } else vita2d_pool_reset();
    vita2d_start_drawing_advanced(t,flags);
    if(!p2_active75()){paired25=0;return;}
    SceGxmContext *ctx=vita2d_get_context();
    sceGxmSetViewport(ctx,w*.5f,w*.5f,h*.5f,-h*.5f,.5f,.5f);
    sceGxmSetFrontDepthFunc(ctx,SCE_GXM_DEPTH_FUNC_ALWAYS);
    sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_ENABLED);
    vita2d_set_clear_color(color);
    vita2d_clear_screen();
}

/* Low detail proxies for live VM objects. Position, size and heading come from the game. */
typedef struct {
    vita2d_color_vertex *dst;
    unsigned count;
    float x,y,z,c,s;
} Shape;
static void box(Shape *b,float x,float y,float z,float dx,float dy,float dz,float tilt,uint32_t color){
    const unsigned char idx[36]={0,2,3,0,3,1, 4,5,7,4,7,6, 0,1,5,0,5,4, 2,6,7,2,7,3, 0,4,6,0,6,2, 1,3,7,1,7,5};
    const unsigned light[6]={126,255,177,217,162,234};
    vita2d_color_vertex v[8];
    float st=sinf(tilt),ct=cosf(tilt);
    for(int i=0;i<8;i++){
        float a=(i&1?dx:-dx),u=(i&2?dy:-dy)+y,w=(i&4?dz:-dz);
        float t=x+a*ct+w*st;
        v[i]=(vita2d_color_vertex){b->x+t*b->c-u*b->s,b->y+t*b->s+u*b->c,b->z+z+w*ct-a*st,color};
    }
    for(int i=0;i<6;i++){
        uint32_t m=light[i],c=0xff000000|(((color&255)*m)>>8)|((((color>>8)&255)*m)&0xff00)|(((((color>>16)&255)*m)&0xff00)<<8);
        for(int j=0;j<6;j++){
            vita2d_color_vertex p=v[idx[i*6+j]];p.color=c;b->dst[b->count++]=p;
        }
    }
}

/* Set and consumed only on the owner thread, before the cull/skin
   workers read their independent snapshots. Never reuse the previous view. */
typedef struct { Vec3 eye,f,right,up; int valid; } SkinView95;
static SkinView95 skin_view95;
static inline int skin_visible95(const SceneActor *a,Vec3 eye,Vec3 f,Vec3 right,Vec3 up){
        Vec3 pos={a->x,a->y,a->z},d=subtract(pos,eye);
        float h=clamp(a->height,4,120),r=clamp(a->radius,3,a->kind==7?220:85),dist=dot(d,f),rad=r+(a->height==1024.f?1024.f:h);
        if(!isfinite(dist)||!isfinite(rad)||!isfinite(a->yaw)||!isfinite(a->pitch)||!isfinite(a->roll)||!isfinite(a->speed)||dist+rad<near_plane||dist-rad>far_plane||
           fabsf(dot(d,right))>dist+1.415f*rad||fabsf(dot(d,up))*1.765f>dist+2.16f*rad)return 0;
    return 1;
}
#include "scheduler-0.1.5.h"
#include "models-5.0.c"
static void draw_actors(Vec3 eye,Vec3 f,Vec3 right,Vec3 up){
    visible=0;
    models_begin();
    if(!num_actors)return;
    begin_rig_cache419(1);
    Shape b={0};
    unsigned fallback[MAX_ACTORS],count42=0,boxes42=0;
    unsigned late74[MAX_ACTORS],nlate74=0;
    float time=(sceKernelGetProcessTimeWide()%60000000ULL)*.000001f;
    static const uint32_t outfits[]={0xff654b28,0xff444e9e,0xffb9b8af,0xff435b49,0xffa08952,0xff724e7d};
    for(unsigned i=0;i<num_actors;i++){
        const SceneActor *a=&actors[i];
        Vec3 pos={a->x,a->y,a->z},d=subtract(pos,eye);
        float h=clamp(a->height,4,120),r=clamp(a->radius,3,a->kind==7?220:85),dist=dot(d,f),rad=r+(a->height==1024.f?1024.f:h);
        if(!isfinite(dist)||!isfinite(rad)||!isfinite(a->yaw)||!isfinite(a->pitch)||!isfinite(a->roll)||!isfinite(a->speed)||dist+rad<near_plane||dist-rad>far_plane||
           fabsf(dot(d,right))>dist+1.415f*rad||fabsf(dot(d,up))*1.765f>dist+2.16f*rad)continue;
        visible|=UINT64_C(1)<<i;
        if(a->flags&64u){late74[nlate74++]=i;continue;}
        if(model_draw(a,time) || (a->flags&6u))continue;
        // Only allocate proxy geometry for missing meshes. Preserve space for
        // actual skinned meshes and keep matrix/program switches out of the loop.
        unsigned boxes=a->kind==1?12:(a->kind==3||a->kind==6)?6:a->kind==2?2:1;
        fallback[count42++]=i;
        boxes42+=boxes;
    }
    while(nlate74)model_draw(actors+late74[--nlate74],time);
    end_rig_cache419();
    if(!count42)return;
    const unsigned bytes=boxes42*36*sizeof(vita2d_color_vertex);
    if(vita2d_pool_free_space()<bytes+196640u)return;
    b.dst=vita2d_pool_memalign(bytes,16);
    if(!b.dst)return;
    for(unsigned j42=0;j42<count42;j42++){
        const SceneActor *a=actors+fallback[j42];
        Vec3 pos={a->x,a->y,a->z};
        float h=clamp(a->height,4,120),r=clamp(a->radius,3,a->kind==7?220:85);
        b.x=pos.x;b.y=pos.y;b.z=pos.z-h;b.c=cosf(a->yaw);b.s=sinf(a->yaw);
        float gait=clamp(a->speed/170.f,0.f,1.f)*sinf(time*10+(a->id%10));
        uint32_t cloth=outfits[a->id%6],skin=(a->id%3==0)?0xff55749c:0xff9ec2e0,dark=0xff2b2626;
        if(a->kind==1){
            float w=clamp(r*.57f,h*.19f,h*.30f);
            box(&b,0,0,h*1.24f,w*.69f,w,h*.36f,0,cloth);
            box(&b,0,0,h*.88f,w*.64f,w*.95f,h*.11f,0,0xff564534);
            if(!(a->flags&1u))box(&b,0,0,h*1.77f,h*.141f,h*.135f,h*.191f,0,skin);
            if(!(a->flags&1u))box(&b,-.018f*h,0,1.94f*h,.148f*h,.14f*h,.06f*h,0,dark);
            for(int j=-1;j<=1;j+=2){
                float phase=gait*j;
                box(&b,.15f*phase*h,j*.48f*w,h*.45f,.46f*w,.40f*w,h*.38f,-phase*.4f,0xff67503d);
                box(&b,(.045f+.29f*phase)*h,j*.48f*w,h*.08f,.166f*h,.43f*w,h*.073f,0,dark);
                box(&b,-phase*h*.13f,j*1.21f*w,1.24f*h,.38f*w,.32f*w,.31f*h,phase*.43f,cloth);
                box(&b,-phase*h*.27f,j*1.21f*w,.9f*h,.37f*w,.31f*w,.085f*h,0,skin);
            }
        }else if(a->kind==3||a->kind==6){
            float l=clamp(r,.75f*h,1.5f*h);
            box(&b,0,0,h*1.10f,l,.42f*h,.45f*h,0,0xff436388);
            box(&b,l,0,h*1.55f,.39f*h,.34f*h,.39f*h,-.1f,0xff567da0);
            for(int j=-1;j<=1;j+=2)for(int k=-1;k<=1;k+=2)
                box(&b,j*.7f*l,k*.28f*h,.42f*h,.12f*h,.11f*h,.44f*h,gait*j*k*.35f,0xff384460);
        }else{
            float sz=clamp(r*.65f,3,16);
            box(&b,0,0,h,sz,.65f*sz,.49f*sz,0,a->kind==2?0xff609db5:cloth);
            if(a->kind==2)box(&b,0,0,h,.18f*sz,.68f*sz,.53f*sz,0,0xffb2dedf);
        }
    }
    for(unsigned first=0;first<b.count;first+=4095){
        unsigned n=b.count-first;
        vita2d_draw_array(SCE_GXM_PRIMITIVE_TRIANGLES,b.dst+first,n>4095?4095:n);
    }
}
extern const char *root500(void);
typedef struct Stream53c Stream53c;
extern Stream53c *ui500_open(const char *,int,int);
extern size_t ui500_read(void *,size_t,size_t,Stream53c *);
extern void ui500_close(Stream53c *);
static void weapon_effect57(void);
#include "viewmodel-5.7.h"

// Quantised incident light on opaque geometry. No extra passes, geometry,
// texture coordinates or materials. Re-evaluate even on a visibility hit.
typedef struct { Vec3 p; float invr2,power; } Local75;
static Local75 sources75[2];
static unsigned count75,lit75,flashes75,fires75,active75,frames75;
static inline unsigned irradiance75(const Batch *b){
    float energy=0;
    for(unsigned j=0;j<count75;j++){
        Local75 l=sources75[j];
        Vec3 d=subtract(b->mid,l.p);
        float x=fmaxf(0,fabsf(d.x)-b->half.x);
        float y=fmaxf(0,fabsf(d.y)-b->half.y);
        float z=fmaxf(0,fabsf(d.z)-b->half.z);
        float r=(x*x+y*y+z*z)*l.invr2;
        if(r<1.f){
            // A whole level-sized wall must never flash as a single lamp.
            float extent=dot(b->half,b->half)*l.invr2;
            energy+=l.power*(1.f-r)*(1.f-r)/(1.f+extent*1.5f);
        }
    }
    unsigned q=(unsigned)(fminf(energy,1.f)*15.f+.5f);
    lit75+=q!=0;
    return q;
}
static inline unsigned local_tint75(unsigned c,unsigned q){
    if(!q)return c;
    unsigned r=c&255u,g=(c>>8)&255u,b=(c>>16)&255u;
    r+=((255-r)*q*11u+128u)>>8;
    g+=((255-g)*q*7u+128u)>>8;
    b+=((255-b)*q*3u+128u)>>8;
    return (c&0xff000000u)|r|(g<<8)|(b<<16);
}
#include "visibility-4.19.h"
#include "spray-2.10.c"
typedef struct {float start,end;uint32_t rgb;} Fog75;
_Static_assert(sizeof(Fog75)==12,"Zone fog ABI");
#include "effects-4.22.c"
// A single batch of clip-space planes samples the *existing* opaque
// depth buffer. 1/(N-i) composes exactly (i+1)/N opacity behind plane i.
// Mark only pixels with a depth value, preserving the separate sky camera.
// No depth readback, per-mesh colour copies, or additional game textures.
// Optional map materials, kept apart from the level atlas and transient pool.
// The game thread publishes the set only at a map boundary.
typedef struct {
    Vec3 pos;
    float half_base[2],min_factor,max_factor,reach_sq,rgb[3];
    uint32_t slot;
} AtmLamp75;
_Static_assert(sizeof(AtmLamp75)==48,"map glare ABI");
enum { ATM_SOURCES018=96, ATM_VISIBLE018=24, ATM_PARTICLES018=256, ATM_LAYER018=64 };
typedef struct {Emitter421 e;Vec3 base;float reach,half_size;uint32_t slot;int rain,active;} AtmWeather75;
typedef struct {unsigned x,y,size;} AtmSheet018;
static AtmLamp75 atm_lamp75[1024];
static AtmWeather75 atm_weather_state75[ATM_SOURCES018];
static AtmSheet018 atm_sheet_rect018[24];
static unsigned atm_n75,atm_nw75,atm_mask75,atm_seen75,atm_hires018;
static Vec3 atm_halo_eye018;
static uint8_t atm_halo_state018[1024];
enum { ATM_CORONAS018=20, ATM_RAYS018=6 };
#if P2_DEV29
static unsigned atm_submitted018[ATM_SOURCES018];
#endif
static vita2d_texture *atm_tex75;
static uint64_t atm_epoch75;
void atm_reset75(void){
    if(atm_tex75)vita2d_wait_rendering_done();
    atm_n75=atm_nw75=atm_mask75=atm_seen75=atm_hires018=0;
    memset(atm_halo_state018,0,sizeof atm_halo_state018);
#if P2_DEV29
    memset(atm_submitted018,0,sizeof atm_submitted018);
#endif
    memset(atm_weather_state75,0,sizeof atm_weather_state75);
    atm_epoch75=sceKernelGetProcessTimeWide();
}
int atm_sheet75(unsigned slot,const uint8_t *src,unsigned w,unsigned h,int corona){
    if(!src||!w||!h||w>1024||h>1024||slot>=24)return 0;
    if(!atm_tex75){
        atm_tex75=vita2d_create_empty_texture(256,512);
        if(!atm_tex75)return 0;
        vita2d_texture_set_filters(atm_tex75,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    }
    uint8_t *dst=vita2d_texture_get_datap(atm_tex75);
    if(!dst)return 0;
    AtmSheet018 rect={(slot%4)*64,64*(slot/4),64};
    // The final 128 rows of the existing atlas can hold two full-size coronas.
    if(corona && w>=128 && h>=128 && atm_hires018<2)
        rect=(AtmSheet018){128*atm_hires018++,384,128};
    atm_sheet_rect018[slot]=rect;
    unsigned s=rect.size;
    dst+=4*(rect.x+256*rect.y);
    for(unsigned y=0;y<s;y++)for(unsigned x=0;x<s;x++){
        unsigned sum[4]={0},n=0;
        for(unsigned j=y*h/s;j<((y+1)*h+s-1)/s;j++)for(unsigned i=x*w/s;i<((x+1)*w+s-1)/s;i++){
            const uint8_t *a=src+4*(j*w+i);
            for(unsigned k=0;k<4;k++)sum[k]+=a[k];
            ++n;
        }
        for(unsigned k=0;k<4;k++)dst[(y*256+x)*4+k]=(uint8_t)((sum[k]+n/2)/n);
    }
    atm_mask75|=1u<<slot;return 1;
}
void atm_lamps75(const AtmLamp75 *p,unsigned n){
    for(unsigned i=0;i<n&&i<1024;i++){
        if(p[i].slot>=24||!(atm_mask75&(1u<<p[i].slot)))continue;
        atm_lamp75[atm_n75++]=p[i];
    }
}
void atm_weather75(const Emitter421 *e,unsigned slot,int rain){
    if(atm_nw75>=ATM_SOURCES018)return;
    AtmWeather75 *a=&atm_weather_state75[atm_nw75++];
    a->e=*e;a->slot=slot;a->rain=rain;
    float life=clamp(fmaxf(e->life[0],e->life[1]),0.f,180.f), extent_sq=0.f;
    float size=fmaxf(fmaxf(e->size[0],e->size[1]),fmaxf(e->size[2],e->size[3])),scale=1.f;
    if(e->flags&32u)for(unsigned i=0;i<e->key_count;i++)scale=fmaxf(scale,e->keys[i][1]);
    size=fminf(512.f,size*scale);
    for(unsigned k=0;k<3;k++){
        float p=fabsf(e->offset[k])+fmaxf(fabsf(e->location[2*k]),fabsf(e->location[2*k+1]));
        float v=fmaxf(fabsf(e->velocity[2*k]),fabsf(e->velocity[2*k+1]));
        float extent=p+v*life+.5f*fabsf(e->accel[k])*life*life;
        extent_sq+=extent*extent;
    }
    a->half_size=fmaxf(0.f,size);
    a->reach=sqrtf(extent_sq)+a->half_size*1.415f;
}
void atm_move75(unsigned i,const float *xyz,int active){
    if(i>=atm_nw75||!xyz)return;
    AtmWeather75 *p=atm_weather_state75+i;
    p->active=active&&p->slot<24&&(atm_mask75&(1u<<p->slot));
    memcpy(&p->base,xyz,sizeof(Vec3));
}
static void atm_quad75(vita2d_texture_vertex *v,unsigned slot,Vec3 p,Vec3 r,Vec3 u,float w,float h){
    const AtmSheet018 rect=atm_sheet_rect018[slot];
    static const unsigned ix[6]={0,1,2,2,1,3};
    for(unsigned j=0;j<6;j++){
        unsigned i=ix[j];
        Vec3 a=add414(add414(p,r,(i&1)?w:-w),u,(i&2)?-h:h);
        v[j]=(vita2d_texture_vertex){a.x,a.y,a.z,(rect.x+((i&1)?rect.size-.5f:.5f))/256.f,(rect.y+((i&2)?rect.size-.5f:.5f))/512.f};
    }
}
static int atm_submit75(SceGxmContext *ctx,vita2d_texture_vertex *v,unsigned n,const float *tint){
    extern const SceGxmProgramParameter *_vita2d_textureTintColorParam;
    void *buf=NULL;
    if(!n||sceGxmReserveFragmentDefaultUniformBuffer(ctx,&buf)<0||!buf||
       sceGxmSetUniformDataF(buf,_vita2d_textureTintColorParam,0,4,tint)<0)return 0;
    sceGxmSetVertexStream(ctx,0,v);
    return sceGxmDraw(ctx,SCE_GXM_PRIMITIVE_TRIANGLES,SCE_GXM_INDEX_FORMAT_U16,vita2d_get_linear_indices(),n)==0;
}
static void atm_accumulate018(const Emitter421 *e,float u,float opacity,float tint[4]){
    float white[5]={0.f,1.f,1.f,1.f,1.f};
    const float *from=white,*to=white;
    for(unsigned i=0;i<e->color_count;i++){
        to=e->color[i];
        if(to[0]>=u)break;
        from=to;
    }
    float weight=to[0]>from[0]?clamp((u-from[0])/(to[0]-from[0]),0.f,1.f):1.f;
    float rgb_gain=e->style==1?1.f:opacity;
    for(unsigned k=1;k<4;k++)tint[k-1]+=(from[k]+weight*(to[k]-from[k]))*rgb_gain;
    tint[3]+=e->style==1?(from[4]+weight*(to[4]-from[4]))*opacity:1.f;
}
static unsigned atm_pick_halo018(Vec3 eye,Vec3 front,Vec3 right,Vec3 up,float zoom,float farz,
    float depth[ATM_CORONAS018],unsigned ix[ATM_CORONAS018]){
    unsigned n=0;
    for(unsigned i=0;i<atm_n75;i++){
        const AtmLamp75 *lamp=atm_lamp75+i;
        Vec3 d=subtract(lamp->pos,eye);
        float z=dot(d,front),distance_sq=dot(d,d);
        if(!(z>12.f&&z<farz&&distance_sq<lamp->reach_sq)||
           fabsf(dot(d,right)*zoom)>z*1.12f||fabsf(dot(d,up)*zoom)>z*.65f)continue;
        unsigned j=n;
        if(j>=ATM_CORONAS018){if(z>=depth[ATM_CORONAS018-1])continue;j=ATM_CORONAS018-1;}
        while(j&&depth[j-1]>z){depth[j]=depth[j-1];ix[j]=ix[j-1];j--;}
        depth[j]=z;ix[j]=i;if(n<ATM_CORONAS018)n++;
    }
    return n;
}
void atm_probe_halo018(const float (*p)[3],float yaw,float pitch,float roll,float zoom,
    void *vm,int (*blocked)(void *,const float (*)[3],const float (*)[3])){
    if(!atm_n75)return;
    memset(atm_halo_state018,0,sizeof atm_halo_state018);
    Vec3 eye={(*p)[0],(*p)[1],(*p)[2]};
    atm_halo_eye018=eye;
    float y=sinf(yaw),x=cosf(yaw),sn=sinf(pitch),cs=cosf(pitch);
    Vec3 right={-y,x,0},up={-x*sn,-y*sn,cs},front={x*cs,y*cs,sn};
    if(fabsf(roll)>.00001f){
        float co=cosf(roll),si=sinf(roll);
        Vec3 u=up,r=right;
        right=(Vec3){co*r.x-si*u.x,co*r.y-si*u.y,co*r.z-si*u.z};
        up=(Vec3){si*r.x+co*u.x,si*r.y+co*u.y,si*r.z+co*u.z};
    }
    zoom=isfinite(zoom)?clamp(zoom,.22f,24.f):1.f;
    float depth[ATM_CORONAS018];
    unsigned ix[ATM_CORONAS018],n=atm_pick_halo018(eye,front,right,up,zoom,INFINITY,depth,ix);
    for(unsigned i=0;i<n&&i<ATM_RAYS018;i++){
        Vec3 center=atm_lamp75[ix[i]].pos;
        float target[3]={center.x,center.y,center.z};
        atm_halo_state018[ix[i]]=blocked(vm,p,&target)?2:1;
    }
}
static void atm_draw75(Vec3 eye,Vec3 front,Vec3 right,Vec3 up,const float *m,float zoom,float farz){
    if(!atm_tex75||(!atm_n75&&!atm_nw75))return;
    const Fog75 fog=fx30.distance75;
    float end=fog.end>fog.start&&fog.end>0?fminf(fog.end,farz):farz;
    float t=(float)(sceKernelGetProcessTimeWide()-atm_epoch75)*1e-6f;
    enum{RAIN=ATM_PARTICLES018};
    float depth[ATM_CORONAS018];
    unsigned ix[ATM_CORONAS018],n=atm_pick_halo018(eye,front,right,up,zoom,farz,depth,ix);
    int same_eye=eye.x==atm_halo_eye018.x&&eye.y==atm_halo_eye018.y&&eye.z==atm_halo_eye018.z;
    unsigned order[ATM_VISIBLE018],visible=0;
    float distance[ATM_VISIBLE018];
    for(unsigned j=0;j<atm_nw75;j++){
        AtmWeather75 *a=&atm_weather_state75[j];
        if(!a->active)continue;
        Vec3 d=subtract(a->base,eye);
        float z=dot(d,front),bound=a->reach;
        if(a->rain>=2 && (z+bound<12.f||z-bound>farz||
            fabsf(dot(d,right)*zoom)>z*1.08f+bound*(zoom+1.08f)||
            fabsf(dot(d,up)*zoom)>z*.63f+bound*(zoom+.63f)))continue;
        // Prefer nearby layers but account for the authored size of a
        // projected card. Bound its influence so small lights/sparks survive.
        float coverage=a->half_size*zoom/fmaxf(12.f,z);
        float score=a->rain<2?0.f:dot(d,d)/(1.f+fminf(1.f,8.f*coverage));
        unsigned i=visible;
        if(i==ATM_VISIBLE018){if(score>=distance[i-1])continue;i--;}
        while(i&&score<distance[i-1]){distance[i]=distance[i-1];order[i]=order[i-1];i--;}
        distance[i]=score;order[i]=j;
        if(visible<ATM_VISIBLE018)visible++;
    }
    if(!n&&!visible)return;
    unsigned bytes=(n+(visible?RAIN:0))*6u*sizeof(vita2d_texture_vertex);
    if(vita2d_pool_free_space()<bytes+131072u)return;
    vita2d_texture_vertex *v=vita2d_pool_memalign(bytes,16);
    if(!v)return;
    SceGxmContext *ctx=vita2d_get_context();
    extern SceGxmVertexProgram *_vita2d_textureVertexProgram;
    extern SceGxmFragmentProgram *_vita2d_textureTintFragmentProgram,*atmosphere_brighten018;
    extern const SceGxmProgramParameter *_vita2d_textureWvpParam;
    void *buf=NULL;
    sceGxmSetVertexProgram(ctx,_vita2d_textureVertexProgram);
    if(sceGxmReserveVertexDefaultUniformBuffer(ctx,&buf)<0||!buf||
       sceGxmSetUniformDataF(buf,_vita2d_textureWvpParam,0,16,m)<0)return;
    sceGxmSetFrontDepthFunc(ctx,SCE_GXM_DEPTH_FUNC_LESS);
    sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_DISABLED);
    vita2d_set_blend_mode_add(1);
    sceGxmSetFragmentProgram(ctx,_vita2d_textureTintFragmentProgram);
    sceGxmSetFragmentTexture(ctx,0,&atm_tex75->gxm_tex);
    unsigned glows=0,drops=0,mists=0,used=0,clear_halo=0,blocked_halo=0;
    for(unsigned j=0;j<n;j++){
        unsigned state=same_eye?atm_halo_state018[ix[j]]:0;
        if(state==2){blocked_halo++;continue;}
        sceGxmSetFrontDepthFunc(ctx,state==1?SCE_GXM_DEPTH_FUNC_ALWAYS:SCE_GXM_DEPTH_FUNC_LESS);
        clear_halo+=state==1;
        const AtmLamp75 *a=atm_lamp75+ix[j];
        float z=depth[j];
        Vec3 d=subtract(a->pos,eye);
        // The size is proportional to eye distance until the authored limits.
        // The original corona adds the texture's RGB in display space.
        float factor=clamp(sqrtf(dot(d,d))*.001f,a->min_factor,a->max_factor);
        float w=a->half_base[0]*factor,h=a->half_base[1]*factor;
        float bias=fminf(z*.045f,fminf(10.f,fminf(w,h)*.70f));
        Vec3 center=add414(a->pos,front,-bias);
        float tint[4]={a->rgb[0],a->rgb[1],a->rgb[2],1.f};
        atm_quad75(v+used,a->slot,center,right,up,w,h);
        glows+=atm_submit75(ctx,v+used,6,tint);used+=6;
    }
    sceGxmSetFrontDepthFunc(ctx,SCE_GXM_DEPTH_FUNC_LESS);
    // WeatherEffect.Tick positions the actor relative to ViewTarget. Let the
    // unmodified script move the centre. All sizes and velocities are map data.
    for(unsigned s018=0;s018<visible&&used/6u<n+RAIN;s018++){
        unsigned j=order[s018];
        AtmWeather75 *a=atm_weather_state75+j;
        int water76=a->rain==3,mist=a->rain>=2;
        const Emitter421 *e=&a->e;
        unsigned start=used, count=0;
        float tint[4]={0};
        // Spread the remaining budget across the selected sources. Unused
        // quads roll forward when a layer is sparse or fails its card culls.
        unsigned quota=(n+RAIN-used/6u)/(visible-s018);
        unsigned limit=mist?ATM_LAYER018:RAIN,particles=e->max_particles;
        if(mist&&e->rate>0.f){
            float requested=ceilf(e->rate*fmaxf(e->life[0],e->life[1]));
            if(requested>0&&requested<particles)particles=(unsigned)requested;
        }
        for(unsigned i=0;i<particles&&i<limit&&count<quota;i++){
            unsigned s=1087*i+7919*j+937;
            float life=range421(e->life,s);
            if(!(life>.001f&&life<180.f))continue;
            float tt=t/life+unit210(s+1),u=tt-floorf(tt),age=u*life;
            float xyz[3];
            for(unsigned k=0;k<3;k++)xyz[k]=e->offset[k]+range421(e->location+2*k,s+2+k)+
                range421(e->velocity+2*k,s+5+k)*age+.5f*e->accel[k]*age*age;
            Vec3 p={a->base.x+xyz[0],a->base.y+xyz[1],a->base.z+xyz[2]};
            Vec3 d=subtract(p,eye);float z=dot(d,front);
            float cutoff=(e->flags&256u)||mist?farz:end;
            if(!(z>12.f&&z<cutoff)||fabsf(dot(d,right)*zoom)>z*1.08f||fabsf(dot(d,up)*zoom)>z*.63f)continue;
            float fade=fade421(e,age,life);
            if((e->flags&2u)&&e->fade_out<0.f){
                float start76=fmaxf(0.f,life+e->fade_out);
                fade=age<=start76?1.f:clamp((life-age)/fmaxf(.001f,life-start76),0.f,1.f);
            }
            // Fade modulates the emitted color or alpha; authored sizes
            // still define particle geometry. Keep the existing fountain shading.
            float scale=size421(e,u)*(water76?sqrtf(fade):1.f);
            float w=range421(e->size,s+8)*scale,h=e->flags&64?w:range421(e->size+2,s+9)*scale;
            if(!(w>0&&w<512&&h>0&&h<512))continue;
            Vec3 axis=a->rain==1?(Vec3){0.f,0.f,1.f}:up,side=right;
            // The plane of a PTDU_Normal ripple remains fixed as the
            // observer moves. PTDU_Up aligns with the velocity vector.
            if(mist && e->direction==4u){
                side=(Vec3){1,0,0};axis=(Vec3){0,1,0};
            }else if(mist && e->direction==1u){
                Vec3 velocity={range421(e->velocity,s+5)+e->accel[0]*age,
                    range421(e->velocity+2,s+6)+e->accel[1]*age,
                    range421(e->velocity+4,s+7)+e->accel[2]*age};
                float dx=dot(velocity,right),dy=dot(velocity,up);
                float norm=sqrtf(dx*dx+dy*dy);
                if(norm>.01f){
                    float cs=dy/norm,sn=dx/norm;
                    side=add414((Vec3){right.x*cs,right.y*cs,right.z*cs},up,-sn);
                    axis=add414((Vec3){up.x*cs,up.y*cs,up.z*cs},right,sn);
                }
            }
            if((e->flags&16u)&&a->rain!=1){
                float angle=6.283185f*age*range421(e->spin,s+21);
                float c=cosf(angle),sn=sinf(angle);
                Vec3 r0=side,u0=axis;
                side=add414((Vec3){r0.x*c,r0.y*c,r0.z*c},u0,sn);
                axis=add414((Vec3){u0.x*c,u0.y*c,u0.z*c},r0,-sn);
            }
            atm_quad75(v+used,a->slot,p,side,axis,w,h);
            unsigned cols=e->cols,rows=e->rows,cells=cols*rows;
            if(cells>1&&cols<=32&&rows<=32){
                unsigned cell=(unsigned)((e->flags&4?unit210(s+15):u)*cells);
                if(cell>=cells)cell=cells-1;
                AtmSheet018 rect=atm_sheet_rect018[a->slot];
                float x=rect.x,y=rect.y,sheet=rect.size;
                for(unsigned k=0;k<6;k++){
                    vita2d_texture_vertex *vv=v+used+k;
                    float a0=vv->u*256.f-x,b0=vv->v*512.f-y;
                    vv->u=(x+sheet*(cell%cols)/cols+(a0<.5f*sheet?.5f:sheet/cols-.5f))/256.f;
                    vv->v=(y+sheet*(cell/cols)/rows+(b0<.5f*sheet?.5f:sheet/rows-.5f))/512.f;
                }
            }
            // Keep one draw per source. Average authored tints over only
            // the visible particles in that batch, including distance fog.
            if(!(e->flags&256u)&&fog.end>fog.start&&fog.end>0.f)
                fade*=clamp((fog.end-z)/(fog.end-fog.start),0.f,1.f);
            atm_accumulate018(e,u,fade,tint);
            count++;
            used+=6;
        }
        if(count){
            for(unsigned k=0;k<4;k++)tint[k]/=count;
            // The Vita additive pass is ONE + ONE. Keep overlapping
            // water sprites within its 8-bit colour range without affecting
            // authored motion, sheet timing, mist, rain or other emitters.
            if(water76 && e->style==6){
                float exposure=1.f/sqrtf(fmaxf(1.f,(float)particles));
                for(unsigned channel=0;channel<3;channel++)tint[channel]*=exposure;
            }
            vita2d_set_blend_mode_add(e->style!=1);
            SceGxmFragmentProgram *program=e->style==6&&atmosphere_brighten018?
                atmosphere_brighten018:_vita2d_textureTintFragmentProgram;
            sceGxmSetFragmentProgram(ctx,program);
            if(atm_submit75(ctx,v+start,used-start,tint)){
                if(mist)mists+=count;else drops+=count;
#if P2_DEV29
                if(!atm_submitted018[j]){
                    atm_submitted018[j]=count;
                    char line018[180];
                    snprintf(line018,sizeof line018,"FX018 layer=%u slot=%u style=%u quads=%u tex=%s",
                        j,a->slot,e->style,count,e->texture);
                    runtime_console_line(line018);
                }
#endif
            }
        }
    }
    vita2d_set_blend_mode_add(0);
    sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_ENABLED);
    unsigned seen=(glows?1u:0)|(drops?2u:0)|(mists?4u:0);
    if(seen&~atm_seen75){
        atm_seen75|=seen;
        char line[200];snprintf(line,sizeof line,"ATM75 draw coronas=%u weather=%u ambient=%u sources=%u visible=%u hires=%u brighten=%d halo_clear=%u halo_blocked=%u",
            glows,drops,mists,atm_nw75,visible,atm_hires018,atmosphere_brighten018!=NULL,clear_halo,blocked_halo);
        runtime_console_line(line);
    }
}

// Pool vertices live for this frame only. The stencil prepass runs once.
static struct {
    vita2d_color_vertex *v;
    float at[20];
    unsigned n,next;
    int menu;
    Fog75 fog;
} fog79b;
static int fog_boundary94(float depth){
    return fog79b.next<fog79b.n && fog79b.at[fog79b.n-1-fog79b.next]>=depth;
}
static void distance_fog75(Fog75 fog,float nearz,float farz,float scale,int menu){
    fog79b.n=fog79b.next=0;
    if(!(fog.end>fog.start && fog.end>nearz && farz>nearz && fog.start<farz) ||
       !isfinite(fog.start)||!isfinite(fog.end)||!isfinite(farz))return;
    const unsigned first=(unsigned)clamp(floorf((nearz-fog.start)/(fog.end-fog.start)*16.f+.5f),0.f,16.f);
    const unsigned steps=menu?20:16;
    unsigned count=0;
    const float span=fog.end-fog.start;
    const float k=scale*farz/(farz-nearz);
    const unsigned bytes=(steps+1)*6*sizeof(vita2d_color_vertex);
    if(vita2d_pool_free_space()<bytes+8192)return;
    vita2d_color_vertex *v=vita2d_pool_memalign(bytes,16);
    if(!v)return;
    static const unsigned ix[6]={0,1,2,2,1,3};
    unsigned planes=0;
    unsigned plane_index[20];
    for(unsigned i=1;i<=steps;i++){
        float d=fog.start+span*((float)i-.5f)/steps;
        /* Collapse all fog thresholds passed before the near plane into one.
           Keep the original accumulation for the last threshold at the eye. */
        if(!menu && i<first)continue;
        plane_index[planes]=i;
        if(d>=farz)break;
        fog79b.at[planes++]=d;
    }
    for(unsigned j79=0;j79<=planes;j79++){
        const unsigned i=j79?planes+1-j79:0;
        float z=.999999f;
        uint32_t color=0;
        if(i){
            const float distance=fog79b.at[i-1];
            z=clamp(1.f-scale+k*(1.f-nearz/fmaxf(nearz,distance)),0.f,.999998f);
            unsigned left=steps+1-plane_index[i-1];
            if(!menu && i==1 && plane_index[0]>1){
                const unsigned alpha=(255u*plane_index[0]+steps/2)/steps;
                color=(fog.rgb&0xffffffu)|(alpha<<24);
            }else
            color=(fog.rgb&0xffffffu)|(((255u+left/2)/left)<<24);
        }
        for(unsigned j=0;j<6;j++){
            unsigned c=ix[j];
            v[count++]=(vita2d_color_vertex){(c&1)?1.f:-1.f,(c&2)?-1.f:1.f,z,color};
        }
    }
    if(count<=6)return;
    fog79b.v=v;fog79b.n=planes;fog79b.menu=menu;fog79b.fog=fog;
    if(menu)fog_until79b(-INFINITY);
}
static void fog_until79b(float depth){
    const unsigned first=fog79b.next, n=fog79b.n;
    unsigned end=first;
    while(end<n && fog79b.at[n-1-end]>=depth)++end;
    if(end==first)return;
    vita2d_color_vertex *v=fog79b.v;
    SceGxmContext *ctx=vita2d_get_context();
    extern SceGxmVertexProgram *_vita2d_colorVertexProgram;
    extern SceGxmFragmentProgram *_vita2d_colorFragmentProgram;
    extern const SceGxmProgramParameter *_vita2d_colorWvpParam;
    static const float identity[16]={1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1};
    sceGxmSetVertexProgram(ctx,_vita2d_colorVertexProgram);
    sceGxmSetFragmentProgram(ctx,_vita2d_colorFragmentProgram);
    void *buf=NULL;
    if(sceGxmReserveVertexDefaultUniformBuffer(ctx,&buf)<0||!buf||
       sceGxmSetUniformDataF(buf,_vita2d_colorWvpParam,0,16,identity)<0)return;
    sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_DISABLED);
    sceGxmSetFrontDepthFunc(ctx,SCE_GXM_DEPTH_FUNC_LESS);
    sceGxmSetFrontStencilRef(ctx,128);
    int rc=0;
    if(!first){
    sceGxmSetFrontStencilFunc(ctx,SCE_GXM_STENCIL_FUNC_ALWAYS,SCE_GXM_STENCIL_OP_KEEP,
        SCE_GXM_STENCIL_OP_REPLACE,SCE_GXM_STENCIL_OP_ZERO,128,128);
    sceGxmSetVertexStream(ctx,0,v);
    rc=sceGxmDraw(ctx,SCE_GXM_PRIMITIVE_TRIANGLES,SCE_GXM_INDEX_FORMAT_U16,vita2d_get_linear_indices(),6);
    }
    sceGxmSetFrontStencilFunc(ctx,SCE_GXM_STENCIL_FUNC_EQUAL,SCE_GXM_STENCIL_OP_KEEP,
        SCE_GXM_STENCIL_OP_KEEP,SCE_GXM_STENCIL_OP_KEEP,128,0);
    sceGxmSetVertexStream(ctx,0,v+6*(1+first));
    if(rc>=0)rc=sceGxmDraw(ctx,SCE_GXM_PRIMITIVE_TRIANGLES,SCE_GXM_INDEX_FORMAT_U16,vita2d_get_linear_indices(),6*(end-first));
    sceGxmSetFrontStencilRef(ctx,1);
    sceGxmSetFrontStencilFunc(ctx,SCE_GXM_STENCIL_FUNC_ALWAYS,SCE_GXM_STENCIL_OP_KEEP,
        SCE_GXM_STENCIL_OP_KEEP,SCE_GXM_STENCIL_OP_KEEP,255,255);
    if(depth==-INFINITY)sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_ENABLED);
    fog79b.next=rc<0?fog79b.n:end;
    const int menu=fog79b.menu;
    const Fog75 fog=fog79b.fog;
    static Fog75 last[2];static unsigned errors;
    if(rc<0){if(!errors++)runtime_console_line("FOG75 draw failed");}
    else if(memcmp(last+menu,&fog,sizeof fog)!=0){
        last[menu]=fog;
        char msg[132];snprintf(msg,sizeof msg,"FOG75 menu=%d range=%.2f..%.2f abgr=%06x steps=%u",menu,
           (double)fog.start,(double)fog.end,(unsigned)(fog.rgb&0xffffffu),fog79b.n);
        runtime_console_line(msg);
    }
}
extern uint32_t view_flash63(float *);
static void local_lights75(Vec3 eye,Vec3 front,Vec3 right,Vec3 up){
    float v[6];count75=0;
    if(view_flash63(v)&&v[0]>0 && v[0]<256 && fabsf(v[1])<160 && fabsf(v[2])<160 &&
       v[3]>0 && v[3]<512 && v[4]>0 && v[4]<=1){
        Vec3 p=eye;
        p.x+=front.x*v[0]+right.x*v[1]+up.x*v[2];
        p.y+=front.y*v[0]+right.y*v[1]+up.y*v[2];
        p.z+=front.z*v[0]+right.z*v[1]+up.z*v[2];
        float radius=clamp(115.f+4.f*v[3],140.f,310.f);
        sources75[count75++]=(Local75){p,1.f/(radius*radius),v[4]};
        flashes75++;
    }
    unsigned n=count75;float best=1250.f*1250.f;
    for(unsigned i=0;i<fx30.count&&i<32;i++){
        FxEmitter30 e=fx30.emit[i];
        if(!(e.flags&(1u|256u|FX_FIRE_LINE419)) || !(e.h>0 && e.h<=100))continue;
        Vec3 d=subtract(e.pos,eye);float ds=dot(d,d);
        if(!(ds<best) || dot(d,front)<-180.f)continue;
        float radius=clamp(76.f+2.1f*e.h,85.f,245.f);
        e.pos.z+=e.h*.5f;
        sources75[n]=(Local75){e.pos,1.f/(radius*radius),clamp(.015f*e.h,.13f,.78f)};
        best=ds;count75=n+1;
    }
    fires75+=count75>n;
    active75+=count75!=0;
    if(++frames75==120){
        if(active75){
            char msg[132];snprintf(msg,sizeof msg,"LIGHT75 frames=%u muzzle=%u fire=%u lit_batches=%u",active75,flashes75,fires75,lit75);
            runtime_console_line(msg);
        }
        active75=frames75=flashes75=fires75=lit75=0;
    }
}
extern const char *root500(void);
typedef struct Stream53c Stream53c;
extern Stream53c *ui500_open(const char *,int,int);
extern size_t ui500_read(void *,size_t,size_t,Stream53c *);
extern void ui500_close(Stream53c *);
#include "weapons-4.22.h"
static void draw_sky48(Vec3 front,Vec3 right,Vec3 up,float zoom);
static void sky_prepare415(void);
// Texture coordinates of a TexEnvMap are generated from the reflected eye ray.
static void reflect57(Vec3 eye,Vec3 front,float farz){
    for(unsigned e=0;e<(switch_count41?ng:envn80);e++){
        unsigned i=switch_count41?e:envgroups80[e];if(i>=ng)continue;
        const Batch *g=groups+i;
        if(g->mat>=1024||!env57[g->mat])continue;
        Vec3 rel={g->mid.x-eye.x,g->mid.y-eye.y,g->mid.z-eye.z};
        float depth=dot(front,rel),radius=g->half.x+g->half.y+g->half.z;
        if(depth< -radius||depth>farz+radius)continue;
        for(unsigned j=0;j<g->n;j++){
            vita2d_texture_vertex *v=face600(g->first+j);
            Vec3 n;float norm;
            if(normalbase80[i]!=~0u&&!switch_count41){
                unsigned idx=normalbase80[i]+j;n=normals80[idx].n;norm=normals80[idx].norm;
            }else{
            Vec3 a={v[1].x-v[0].x,v[1].y-v[0].y,v[1].z-v[0].z},b={v[2].x-v[0].x,v[2].y-v[0].y,v[2].z-v[0].z};
            n=(Vec3){a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};
            norm=dot(n,n);
            }
            if(norm<1e-10f)continue;
            for(int k=0;k<3;k++){
                Vec3 d={v[k].x-eye.x,v[k].y-eye.y,v[k].z-eye.z};
                float q=2.f*dot(n,d)/norm;
                float z=(d.z-n.z*q)/sqrtf(fmaxf(dot(d,d),1.e-8f));
                float u=.5f+atan2f(d.y-n.y*q,d.x-n.x*q)*.1591549431f;
                if(k)u+=roundf(v->u-u);
                v[k].u=u;
                v[k].v=.5f+asinf(fminf(1.f,fmaxf(-1.f,z)))*.3183098862f;
            }
        }
    }
}
static int sky_page415;
void visibility_start80(float vx,float vy,float vz,float yaw,float pitch){
    sched015_tick(skin80.thread,cull80.thread);
    Camera c={.feet={vx,vy,vz},.yaw=yaw,.pitch=pitch};
    float y=sinf(c.yaw),x=cosf(c.yaw),p=sinf(c.pitch),q=cosf(c.pitch);
    Vec3 eye=c.feet; 
    Vec3 right={-y,x,0}, up={-x*p,-y*p,q}, f={x*q,y*q,p};
    if(fabsf(fx30.roll)>.00001f){
        float co=cosf(fx30.roll),si=sinf(fx30.roll);
        Vec3 u=up,r=right;
        right=(Vec3){co*r.x-si*u.x,co*r.y-si*u.y,co*r.z-si*u.z};
        up=(Vec3){si*r.x+co*u.x,si*r.y+co*u.y,si*r.z+co*u.z};
    }
    const float zoom=isfinite(fx30.zoom)?clamp(fx30.zoom,.22f,24.f):1.f;
    // The opening flight uses a detached landscape near Z=-41000.
    // Keep normal actor, city and gameplay ranges unchanged.
    const float level_far=eye.z< -30000.f && !strcasecmp(map_name,"intro")?10000.f:
        fmaxf(road_far48(eye),horizon_bsp412?8500.f:far_plane);
    Vec3 cr={right.x*zoom,right.y*zoom,right.z*zoom},cu={up.x*zoom,up.y*zoom,up.z*zoom};
    skin_view95=(SkinView95){eye,f,zoom>1.f?right:cr,zoom>1.f?up:cu,1};
    queue80((View414){eye,f,cr,cu,960.f/544.f,level_far,generation414,ng});
}
static void render(Camera c,int mode)
{
    float y=sinf(c.yaw),x=cosf(c.yaw),p=sinf(c.pitch),q=cosf(c.pitch);
    Vec3 eye=c.feet; 
    Vec3 right={-y,x,0}, up={-x*p,-y*p,q}, f={x*q,y*q,p};
    if(fabsf(fx30.roll)>.00001f){
        float co=cosf(fx30.roll),si=sinf(fx30.roll);
        Vec3 u=up,r=right;
        right=(Vec3){co*r.x-si*u.x,co*r.y-si*u.y,co*r.z-si*u.z};
        up=(Vec3){si*r.x+co*u.x,si*r.y+co*u.y,si*r.z+co*u.z};
    }
    const float zoom=isfinite(fx30.zoom)?clamp(fx30.zoom,.22f,24.f):1.f;
    // The opening flight uses a detached landscape near Z=-41000.
    // Keep normal actor, city and gameplay ranges unchanged.
    const float level_far=eye.z< -30000.f && !strcasecmp(map_name,"intro")?10000.f:
        fmaxf(road_far48(eye),horizon_bsp412?8500.f:far_plane);
    float a=960.f/544.f,k=0.93f*level_far/(level_far-near_plane);
    float m[16]={right.x,up.x*a,(k+0.07f)*f.x,f.x,
                 right.y,up.y*a,(k+0.07f)*f.y,f.y,
                 right.z,up.z*a,(k+0.07f)*f.z,f.z,
                 -dot(right,eye),-dot(up,eye)*a,-(k+0.07f)*dot(f,eye)-k*near_plane,-dot(f,eye)};
    for(int col=0;col<4;col++){m[col*4]*=zoom;m[col*4+1]*=zoom;}
    sky_prepare415();
    unsigned sky75=(fx30.distance75.rgb&0x80000000u)?0xff000000u|fx30.distance75.rgb:0xffefb475;
    begin(target[mode],width22[mode],height22[mode],sky75);
    if(!p2_active75())return;
    draw_sky48(f,right,up,zoom);
    memcpy(_vita2d_ortho_matrix,m,sizeof m);
    sceGxmSetFrontDepthFunc(vita2d_get_context(),SCE_GXM_DEPTH_FUNC_LESS);
    Vec3 cr={right.x*zoom,right.y*zoom,right.z*zoom},cu={up.x*zoom,up.y*zoom,up.z*zoom};
    if(switch_count41)switch_scene41(fx30.injury==1 || fx30.injury==2);
    reflect57(eye,f,level_far);
    local_lights75(eye,f,right,up);
    unsigned masked_count=draw_level25(eye,f,cr,cu,a,level_far);
    // Keep spherical bounds conservative for narrow zooms.
    if(zoom>1.f){cr=right;cu=up;}
    scenery_draw33(eye,f,cr,cu);
    photos_draw415(eye,f);
    world22_draw(eye,f,cr,cu,0,0);
    /* scene_draw has waited for the preceding GPU frame. */
    bytes94=LEAF_UNIF94;
    if(!seen25)memset(free94,0xff,sizeof free94);
    sample_leaf94(0);
    masked_count=drawMasks79g(masked_count);
    draw_actors(eye,f,cr,cu);
    sample_leaf94(1);
    unsigned sorted416=leaf_sort416(masked_count);
    draws25+=sorted416-masked_count;
    distance_fog75(fx30.distance75,near_plane,level_far,.93f,0);
    world22_draw(eye,f,cr,cu,1,sorted416);
    fog_until79b(-INFINITY);
    atm_draw75(eye,f,right,up,m,zoom,level_far);
    draw_spray210(eye,f,right);
    emit30(eye,f,right,up);
    if(!fx30.hide)viewmodel25_draw();
    sample_leaf94(2);
    vita2d_end_drawing();
    memcpy(_vita2d_ortho_matrix,ortho,sizeof ortho);
}
#include "pad-8.2.h"
static void radar_free30(void);
static void free_goals73(void);
static void free_title30(void);
// Return the level buffers before reloading the animated frontend after a finale.
static void release_level212(void){
    drop_rig_cache419();
    vita2d_wait_rendering_done();
    radar_free30();free_goals73();
    free_title30();
    world22_release();
    scenery_release33();
    free_vertices600();
    release_light_scene017();
    terrain_release0112();
    release_textures58();
    photos_free415();
    ground_release412();
    ng=visible=num_actors=0;
}
// Past leave_level the old VM cannot draw this map again. Release its
// vertex/texture buffers before enter() allocates the incoming actors.
static char staged57[49];
void scene_depart42(void){
    staged57[0]=0;
    drop_rig_cache419();
    vita2d_wait_rendering_done();
    free_title30();
    world22_release();
    scenery_release33();
    free_vertices600();
    release_light_scene017();
    terrain_release0112();
    release_textures58();
    photos_free415();
    ground_release412();
    ng=visible=num_actors=0;
}
#include "resume-5.0.h"
#define P2_RESUME42
typedef struct {char path[96];unsigned width,height,stride;void *rgba;} Image65;
extern const char *root500(void);
extern int retail_art65(const char *,Image65 *,unsigned);
static vita2d_texture *job65(Image65 *j,const char *path,unsigned w,unsigned h){
    if(!path||!*path||strlen(path)>=sizeof j->path)return NULL;
    vita2d_texture *t=vita2d_create_empty_texture_format(w,h,SCE_GXM_TEXTURE_FORMAT_A8B8G8R8);
    if(!t)return NULL;
    j->width=w;j->height=h;j->stride=vita2d_texture_get_stride(t);j->rgba=vita2d_texture_get_datap(t);
    if(!j->rgba||j->stride<w*4){vita2d_free_texture(t);j->rgba=NULL;return NULL;}
    memset(j->rgba,0,h*j->stride);
    strcpy(j->path,path);
    vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    return t;
}
static unsigned context76,held76;
static int matinee_forbids_pause96;
#include "interface-5.0.c"
#include "vending-8.2.h"
#include "selector-8.2.h"
#include "sky-4.16.h"
#include "clocks-4.16.h"
static ClockSet37 game_clocks37;
static void log_clock37(const char *phase,const char *name,const Clock37 *c){
    char msg[152];
    snprintf(msg,sizeof msg,
        "CLOCK400 %s %s original=%d actual=%d startup_write=%d last_rc=%d owned=%d",
        phase,name,c->original,c->actual,c->attempted,c->last_result,c->owned);
    runtime_console_line(msg);
}
static void log_clocks37(const char *phase){
    char msg[76];
    log_clock37(phase,"CPU",&game_clocks37.cpu);
    log_clock37(phase,"GPU",&game_clocks37.gpu);
    log_clock37(phase,"XBAR",&game_clocks37.xbar);
    snprintf(msg,sizeof msg,"CLOCK400 %s BUS actual=%d read-only",phase,game_clocks37.bus);
    runtime_console_line(msg);
}
static void scene_clock_start37(void){
    if(game_clocks37.started)return;
    clocks_start37(&game_clocks37);
    clocks_poll37(&game_clocks37);
    log_clocks37("startup");
}
/* Same order as the four fields in the Rust report. Never write on a sample. */
void scene_clock_mhz37(int32_t mhz[4]){
    clocks_poll37(&game_clocks37);
    mhz[0]=game_clocks37.cpu.actual;
    mhz[1]=game_clocks37.gpu.actual;
    mhz[2]=game_clocks37.xbar.actual;
    mhz[3]=game_clocks37.bus;
    for(int i=0;i<4;i++)if(mhz[i]<0)mhz[i]=0;
}
/* Neither renderer thread owns driver state. Stop after the last submission,
   never on a level switch or while returning to the front end. A failed
   wait leaves all storage and handles intact for process cleanup. */
static int stop_render91(int thread,int request,unsigned *flag){
    if(thread<=0)return 0;
    __atomic_store_n(flag,1,__ATOMIC_RELEASE);
    /* A pending token also wakes the worker when the semaphore is already full. */
    sceKernelSignalSema(request,1);
    unsigned timeout=750000;
    int rc=sceKernelWaitThreadEnd(thread,NULL,&timeout);
    if(rc<0)return rc;
    sceKernelDeleteThread(thread);
    sceKernelDeleteSema(request);
    return 1;
}
extern int p2_audio_pending91(void);
int scene_exit_workers91(void){
    finish_leaf94();
    int skin=stop_render91(skin80.thread,skin80.request,&skin80_stop91);
    int cull=stop_render91(cull80.thread,cull80.request,&cull80_stop91);
    int audio=p2_audio_pending91();
    char s[120];
    snprintf(s,sizeof s,"EXIT91 skin=%d cull=%d audio_pending=%d model_pending=%d",skin,cull,audio,model_worker512>=0);
    runtime_console_line(s);
    return skin<0||cull<0||audio||model_worker512>=0;
}
void scene_clock_exit37(void){
    if(!game_clocks37.started)return;
    clocks_stop37(&game_clocks37);
    clocks_poll37(&game_clocks37);
    log_clocks37("exit");
}
#include "radar-8.2.h"
#include "boss-8.2.h"
#include "screen-4.22.h"

#include <malloc.h>
extern unsigned int _newlib_heap_size_user;
void scene_context76(unsigned mode){
    matinee_forbids_pause96=(mode&0x100u)!=0;
    mode&=~0x100u;
    if(context76!=mode){
        if(context76==3||mode==3)runtime_console_line(mode==3?"STATE76 confirm R cancel L":"STATE76 prompt closed");
        if(mode==3)held76|=button_state21&(SCE_CTRL_LTRIGGER|SCE_CTRL_RTRIGGER);
        if(mode==4 || context76==4)pad28_reset();
        context76=mode;
    }
}
static void present(const char *msg,int quality){
    if(quality<0){line21(msg,!strncmp(msg,"ERROR",5)||!strncmp(msg,"PANIC",5));return;}
    begin(NULL,960,544,INK);
    if(!p2_active75())return;
    background30(quality);
    if(brightness27!=100)solid(0,0,960,544,(uint32_t)(abs(brightness27-100)*2)<<24 | (brightness27<100?0:0xffffff));
    char value[64];
    bottom85=496;
    if(panel_open)tasks21();
    else if(!fx30.hide&&!open65){draw_scope414();draw_hud22();radar_draw30();draw_goals73();awards_toast211();}
    overlay30();
    if(!panel_open&&!vend410.active&&!open65)draw_dialog63();
    if(!intro27)draw_pick65();
    if(vend410.active)vend_draw410();
    draw_ballot68();
    if(context76==3&&!panel_open&&!vend410.active&&!open65){
        caption27(480,432,22,836,.5f,CREAM,L27("R  Подтвердить самоубийство      L  Отменить","R  Confirm suicide      L  Cancel"),1);
    }
    if(show_fps&&!fx30.hide){
        snprintf(value,sizeof value,"%u FPS",fps);
        caption27(14,10,18,121,0,CREAM,value,1);
    }
    if(sceKernelGetProcessTimeWide()<notice_until){
        caption27(17.4f,rows85(28),21,820,0,0xff0a0ab4,msg,1);
    }
    finish21(0);
}
#include "sticks-5.7.h"

static SceUID graphics_owner512;
void scene_error(const char *msg){if(ready&&sceKernelGetThreadId()==graphics_owner512)present(msg,-1);}
int scene_boot(void){
    uint64_t graphics49=sceKernelGetProcessTimeWide();
    runtime_console_line("Starting graphics before VM");
    release_debug();
    if(!vita2d_init())return -1;
    init_leaf94();
    scene_clock_start37();
    memcpy(ortho,_vita2d_ortho_matrix,sizeof ortho);
    if(!ui_init())return -2;
    sceCtrlSetSamplingMode(SCE_CTRL_MODE_ANALOG);
    pad28_init();
    graphics_owner512=sceKernelGetThreadId();ready=1;
    // Display the original warning before opening the large model archives.
    show_warning49();
    uint64_t visible49=sceKernelGetProcessTimeWide();
    if(!boot_start51()){
        if(boot_available51(0))reload_profile53();
        missing_modes53();
        vita2d_wait_rendering_done();

        return -53;
    }
    reload_profile53();
    if(!startup516()){vita2d_wait_rendering_done();return -53;}
    char timing51[96];
    snprintf(timing51,sizeof timing51,"BOOT51 warning_scan_us=%u input_wait_ms=%u",(unsigned)active_time71b(sceKernelGetProcessTimeWide()-visible49),(unsigned)(prompt_wait71b/1000));
    runtime_console_line(timing51);
    visible49=sceKernelGetProcessTimeWide();
    audio_ok=1; /* The mixer reports its UAX index separately. */
    char info[84];
    int loaded=0; /* defer model data until the Matinee is running */
    uint64_t models49=sceKernelGetProcessTimeWide();
    if(!viewmodel25_init()){runtime_console_line("ERROR: View GPU allocation failed");return -4;}
    char phases49[144];
    snprintf(phases49,sizeof phases49,"TIMING49 to_warning_us=%u models_us=%u view_us=%u",
        (unsigned)(warning_start49-graphics49),(unsigned)(models49-visible49),
        (unsigned)(sceKernelGetProcessTimeWide()-models49));
    runtime_console_line(phases49);
    snprintf(info,sizeof info,"0.2.0 public beta Graphics ready: %d models, logo=%d, audio direct=%d",loaded,logo21!=NULL,audio_ok);
    runtime_console_line(info);
    return 0;
}

void scene_notice(const char *msg){
    snprintf(notice,sizeof notice,"%.190s",msg?msg:"");
    size_t n=strlen(notice);
    if(n==190){
        while(n&&((unsigned char)notice[n-1]&0xc0)==0x80)n--;
        if(n&&(unsigned char)notice[n-1]>=0xc0)notice[n-1]=0;
    }
    notice_until=sceKernelGetProcessTimeWide()+3000000ULL;
}

void scene_saved27(int ok){scene_notice(ok?L27("Игра сохранена","Game saved"):L27("Не удалось сохранить игру","Save failed"));}
void scene_autosave65(const char *text,int queued){
    if(!ready||sceKernelGetThreadId()!=graphics_owner512)return;
    const char *label=text&&*text?text:L27("Автосохранение...","Auto Saving");
    scene_notice(label);
    if(queued && !loading33 && frames)return; // ordinary presents also draw notice
    // A synchronous fallback still needs a presentation before blocking.
    vita2d_wait_rendering_done();
    if(loading33||!frames)line21(label,0);
    else present(notice,mode);
    runtime_console_line("SAVE65 slot=21 notice before serialization");
}
void scene_loading(const char *map){
    char line[64];snprintf(line,sizeof line,L27(" Загрузка %.45s ..."," Loading %.45s ..."),map);
    runtime_console_line(line);
    if(ready&&!loading33)present(line,-1);
}

// A failed cache read after a committed transfer must not advance the
// simulation, replay the portal event, or draw partially populated batches.
static int run_scene_retry419(const char *map,int recovery,int saved){
    scene_progress33(0);
    scene_depart42();
    SceKernelFreeMemorySizeInfo memory={.size=sizeof memory};
    if(recovery&&!plain418&&sceKernelGetFreeMemorySize(&memory)==0&&memory.size_cdram>=768*1024)
        load_plain418();
    audio_pause(1);
    unsigned last=~0u;
    char title[112];
    snprintf(title,sizeof title,L27("Ошибка загрузки  %.48s","Failed to load  %.48s"),map);
    for(;;){
        if(resume_poll42()){return_to_menu27=2;return 0;}
        SceCtrlData pad={0};
        if(sceCtrlPeekBufferPositive(0,&pad,1)>0){
            unsigned pressed=pad.buttons & ~last;last=pad.buttons;
            if(pressed & SCE_CTRL_CROSS){button_state21=last;scene_begin_travel33(map);return 1;}
            if(pressed & (SCE_CTRL_START|SCE_CTRL_CIRCLE)){
                button_state21=last;return_to_menu27=2;return 0;
            }
            if(recovery&&saved<=0&&(pressed&SCE_CTRL_SQUARE)){button_state21=last;return 2;}
        }
        vita2d_wait_rendering_done();
        begin(NULL,960,544,INK);
        menu_text418(480,214,23,864,.5f,MENU_TEXT_ERROR,title);
        if(scene_failure58[0])menu_text418(480,249,16,864,.5f,MENU_TEXT_ERROR,scene_failure58);
        menu_hint47(289,864,L27("X   Повторить        START   В меню","X   Retry        START   Main menu"));
        if(recovery){
            if(saved>0)menu_hint47(333,864,L27("Автослот обновлён","Autosave updated"));
            else{
                menu_hint47(333,864,L27("Квадрат   Заменить автослот","Square   Replace autosave"));
                if(saved<0)menu_notice47(365,864,L27("Не удалось записать автослот","Could not write autosave"),1);
            }
        }
        finish21(1);
        sceDisplayWaitVblankStart();
    }
}
int scene_retry42(const char *map,int recovery,int saved){
    int action=run_scene_retry419(map,recovery,saved);
    release_menu_font419();
    return action;
}
int scene_stage57(const char *map){
    staged57[0]=0;
    vita2d_wait_rendering_done();
    vend_set410(NULL);vend_assets410();vend_hold410=0;
    free_title30();
    if(!loading33)scene_loading(map);
    progress_frame33(46);
    world22_release();
    scene_failure58[0]=0;
    Source500 *f=open_scene(map);
    const char *err=f?prepare(f,map):"Original map or resource load failed";
    scene_cancel49();
    close_scene21();
    if(err){
        if(!scene_failure58[0])scene_error58(err);
        runtime_console_line(scene_failure58);
        terrain_release0112();
        release_textures58();
        free_vertices600();
        ng=0;
        return -3;
    }
    progress_frame33(93);
    if(!world22_load(map))runtime_console_line("WARNING original dynamic world load failed");
    snprintf(staged57,sizeof staged57,"%.48s",map);
    return 0;
}
static uint64_t first_start518;
void report_first518(void){
    if(!first_start518)return;
    char line[132];
    snprintf(line,sizeof line,"FIRST518 map=%.48s first_draw_ms=%u",map_name,(unsigned)((sceKernelGetProcessTimeWide()-first_start518)/1000));
    runtime_console_line(line);
    first_start518=0;
}
int scene_init(const char *map){
    if (!staged57[0] || strcasecmp(staged57,map)) {
        int result=scene_stage57(map);
        if(result)return result;
    }
    staged57[0]=0;
    progress_frame33(96);
    if(!strcasecmp(map,"intro"))load_intro48();
    snprintf(map_name,sizeof map_name,"%.48s",map);
    sceCtrlSetSamplingMode(SCE_CTRL_MODE_ANALOG);
    scene_progress33(100);
    runtime_console_line("Scene ready");
    first_start518=began513;
    if(began513){
        char msg[152];snprintf(msg,sizeof msg,"TRAVEL513 ready=%s including_graphics_ms=%u sound=%d volume=%d",map,(unsigned)((sceKernelGetProcessTimeWide()-began513)/1000),sound_on,volume27);
        runtime_console_line(msg);began513=0;
    }
    previous=started=sceKernelGetProcessTimeWide();
    memset(contacts48,0,sizeof contacts48);next_contact48=0;
    memset(bursts41,0,sizeof bursts41);count210=0;clock210=0;pad28_reset();hud22.pending=0;
    frames=fps=num_actors=panel_open=0;notice_until=visible=0;expire42=transition_until45=0;pickup42[0]=transition45[0]=0;
    return 0;
}
unsigned scene_input(float *axes,int touching_use){
    memset(axes,0,4*sizeof(float));
    if(resume_poll42())return 1;
    if(intro27 && !strcasecmp(map_name,"suburbs-3") && game.errand_count>=3){
        scene_monday33();
        return 0;
    }
    if(vend410.active){
        SceCtrlData p={0};
        if(sceCtrlPeekBufferPositive(0,&p,1)<=0)return 0x80000000u;
        unsigned pressed=p.buttons&~button_state21;
        button_state21=p.buttons;
        pad28_reset();panel_open=0;previous=sceKernelGetProcessTimeWide();
        return vend_input410(p.buttons,pressed);
    }
    if(hud22.pending){
        int next=hud22.pending;hud22.pending=0;
        pad28_reset();panel_open=0;
        if(next==2&&(campaign27==1||game.day>4))return 0;
        return menu_loop(next==1?PAPER22:next==2?MAP21:STATS22,1)?0:1;
    }
    SceCtrlData p={0};
    if(sceCtrlPeekBufferPositive(0,&p,1)<=0)return 0;
    vend_hold410&=p.buttons;
    p.buttons&=~vend_hold410;
    unsigned pressed=p.buttons&~button_state21;
    button_state21=p.buttons;
    if(matinee_forbids_pause96)pressed&=~SCE_CTRL_START;
    held76&=p.buttons;
    if((context76==1||context76==2) && !(pressed&SCE_CTRL_START)){
        // Matinee takes Enter/Space (Triangle/Cross). Bypass the inventory
        // shortcut, even when the selected item is a map. Leave script maps intact.
        const unsigned skip=SCE_CTRL_TRIANGLE|SCE_CTRL_CROSS;
        held76|=p.buttons;
        pad28_reset();panel_open=0;
        if(pressed&skip)runtime_console_line(context76==2?"SCENE76 request enabled":"SCENE76 request locked");
        return (p.buttons&skip)?8388608u:0;
    }
    p.buttons&=~held76;pressed&=~held76;
    if(context76 && (pressed&SCE_CTRL_START))pressed&=~SCE_CTRL_SELECT;
    // PlayerWatchRocket overrides ActivateItem and Jump. Neither the map
    // shortcut nor a selection tab may intercept those controller actions.
    if(context76==4 && !(pressed&SCE_CTRL_START)){
        axes54(axes,p.lx,p.ly,128,128,sensitivity27,invert_y);
        unsigned zones=pad28_touch93(0);
        unsigned edge=zones&~pad28.previous;
        pad28.previous=zones;
        return ((pressed&SCE_CTRL_TRIANGLE)||(edge&PAD41_ITEM)?32768u:0u)
             | ((pressed&SCE_CTRL_CROSS)?32u:0u);
    }
    if(context76==3 && !(pressed&SCE_CTRL_START)){
        pad28_reset();panel_open=0;
        if(pressed&SCE_CTRL_LTRIGGER)return 131072u;
        return (pressed&SCE_CTRL_RTRIGGER)?128u:0;
    }
    // HANDOFF97: The last unskippable Matinee ends about a second before
    // scene_monday33 owns the map. Do not pause travel with the manual map.
    if((pressed & SCE_CTRL_SELECT) && intro27 && !strcasecmp(map_name,"intro")){
        pressed &= ~SCE_CTRL_SELECT;
        p.buttons &= ~SCE_CTRL_SELECT;
    }
    if(pressed&(SCE_CTRL_START|SCE_CTRL_SELECT)){
        pad28_reset();panel_open=0;
        if(!(pressed&SCE_CTRL_START)&&(campaign27==1||game.day>4)){
            scene_notice(L27("Для этого дня нет карты","No map for this day"));return 0;
        }
        return menu_loop((pressed&SCE_CTRL_START)?PAUSE21:MAP21,1)?0:1;
    }
    uint64_t now=sceKernelGetProcessTimeWide();
    previous=now;
    if(open65&&(pressed&(SCE_CTRL_CIRCLE|SCE_CTRL_TRIANGLE))){
        pad28_reset();
        pressed&=~(SCE_CTRL_CIRCLE|SCE_CTRL_TRIANGLE);
        p.buttons&=~(SCE_CTRL_CIRCLE|SCE_CTRL_TRIANGLE);
    }
    unsigned actions=pad28_input(&p,pressed,now,toggle27,&crouched27,&panel_open,touching_use);
    axes54(axes,p.lx,p.ly,p.rx,p.ry,sensitivity27,invert_y);
    return actions;
}
void scene_draw(float x,float y,float z,float yaw,float pitch){
    skin_view95.valid=0;
    /* Reset a weekday card only on a new campaign or a day change. */
    Camera c={.feet={x,y,z},.yaw=yaw,.pitch=pitch};
    /* Allow the VM to run while the previous frame is being presented.
       Synchronize before reusing the GPU pool, HUD pixels or the target. */
    uint64_t r0=sceKernelGetProcessTimeWide();
    vita2d_wait_rendering_done();
    vend_assets410();
    extra_art65(enabled65);
    prepare68();prepare_goals73();
    prepare_clothing68();
    uint64_t r1=sceKernelGetProcessTimeWide();
    terrain_frame0112(c.feet,c.yaw,r1);
    last_camera=c;
    render(c,mode);
    last_rendered_mode=mode;
    uint64_t r2=sceKernelGetProcessTimeWide();
    present(notice,mode);
    sample_leaf94(3);
    uint64_t now=sceKernelGetProcessTimeWide();frames++;
    scene_wait25+=(uint32_t)(r1-r0);submit25+=(uint32_t)(r2-r1);ui25+=(uint32_t)(now-r2);
    if(++seen25==120){
        char line[162];
        snprintf(line,sizeof line,"GXM %dx%d us/frame wait=%u submit=%u ui=%u world calls=%u triangles=%u",
                 width22[mode],height22[mode],scene_wait25/120,submit25/120,ui25/120,(draws25-mask_saved94-alpha_saved94)/120,faces25/120);
        runtime_console_line(line);
        report_rig_cache419();report_skin80();report_draw512(fps);
#if P2_DEV29
        report_faces0112();
#endif
        snprintf(line,sizeof line,"CULL80 submitted=%u used=%u fallback=%u busy=%u reflected=%u normals=%u merged=%u",cull80.submitted,cull80.used,cull80.late,cull80.skipped,envn80,normaln80,merged80);
        runtime_console_line(line);
        cull80.submitted=cull80.used=cull80.late=cull80.skipped=merged80=0;
        snprintf(line,sizeof line,"OPAQUE66 draws=%u reused_tints=%u skipped_binds=%u",report66[0],report66[1],report66[2]);
        runtime_console_line(line);
        snprintf(line,sizeof line,"LEAF94 saved/120 frames mask=%u alpha=%u pool_fallback=%u",mask_saved94,alpha_saved94,low_pool94);
        runtime_console_line(line);
        mask_saved94=alpha_saved94=low_pool94=0;
        snprintf(line,sizeof line,"POOL94 private=%u peak=%u min_free before_actors=%u after_actors=%u after_hands=%u after_hud=%u",
                 arena94?LEAF_CAP94:0,peak94,free94[0],free94[1],free94[2],free94[3]);
        runtime_console_line(line);
        peak94=0;
        seen25=scene_wait25=submit25=ui25=draws25=faces25=0;
    }
    if(now-started>=1000000){fps=frames*1000000ULL/(now-started);frames=0;started=now;}
}

#include "story-3.0.c"

extern SceGxmFragmentProgram *light_cut_program017;
extern const SceGxmProgramParameter *light_wvp017;
static unsigned cut_page017(unsigned group){
    if(!light_uv017||!light_cut_program017||group>=ng)return 0;
    unsigned flag=illum57[group],page=(flag>>9)&31u;
    return (flag&0xc000u)==0xc000u && page<=light_header017.pages && light_page_ready017(page) ? page : 0;
}
static unsigned cut_mesh_light018(unsigned group){
    if(group>=ng || groups[group].first<horizon_bsp412 || plant412[groups[group].mat])return 0;
    unsigned flag=illum57[group];
    return (flag&0xfe00u)==0xa000u?flag:0;
}
static unsigned cut_mesh_tint018(unsigned group){
    unsigned flag=cut_mesh_light018(group);
    return flag?tint_source77(0xff000000u,flag):0;
}
static int cut_same017(unsigned a,unsigned b){
    if(cut_mesh_light018(a)!=cut_mesh_light018(b))return 0;
    unsigned page=cut_page017(a);
    if(page!=cut_page017(b))return 0;
    // The index list references the lowest base face. Only combine runs
    // whose compact second stream has the same relative vertex offsets.
    return !page || light_first017[a]+groups[b].first==light_first017[b]+groups[a].first;
}
static int cut_draw017(SceGxmContext *ctx,unsigned group,const Batch *b,Run94 run){
    extern int p2_wvp60b(const SceGxmProgramParameter *,int);
    unsigned page=cut_page017(group);
    if(!page || run.first>b->first || b->first-run.first>light_first017[group])return 0;
    unsigned start=light_first017[group]-(b->first-run.first);
    if(start>=light_header017.faces)return 0;
    sceGxmSetVertexProgram(ctx,light_vertex017);
    sceGxmSetFragmentProgram(ctx,light_cut_program017);
    return p2_wvp60b(light_wvp017,1) &&
        sceGxmSetFragmentTexture(ctx,0,&terrain_texture0112(b->mat)->gxm_tex)>=0 &&
        sceGxmSetFragmentTexture(ctx,1,&light_tex017[page-1])>=0 &&
        sceGxmSetVertexStream(ctx,0,face600(run.first))>=0 &&
        sceGxmSetVertexStream(ctx,1,light_uv017+start*6u)>=0 &&
        sceGxmDraw(ctx,SCE_GXM_PRIMITIVE_TRIANGLES,SCE_GXM_INDEX_FORMAT_U16,run.idx,3*run.faces)==0;
}
