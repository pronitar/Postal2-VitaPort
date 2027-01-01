/* Optional world-only light atlas data. Static base geometry remains unchanged. */
enum { LIGHT_PAGES017=31, LIGHT_FACES017=49150, LIGHT_DXT_BYTES017=5u<<19 };
typedef struct { uint32_t width,height; size_t dxt; } LightPage017;
static struct {
    size_t uv_offset;
    unsigned faces,pages;
    LightPage017 page[LIGHT_PAGES017];
} light_header017;
static SceUID light_uid017=-1;
static SceUID light_atlas_uid017=-1;
static unsigned light_hits017[LIGHT_PAGES017];
static uint32_t light_loaded017;
static size_t light_resident017;
static const uint16_t *light_uv017;
static SceGxmTexture light_tex017[LIGHT_PAGES017];
static uint16_t light_first017[MAX_BATCHES];

extern SceGxmVertexProgram *light_vertex017;
extern SceGxmFragmentProgram *light_fragment017;
extern int draw_light017(const vita2d_texture *,const SceGxmTexture *,const vita2d_texture_vertex *,
                         const uint16_t *,unsigned,unsigned);

static void release_light_scene017(void){
    if(light_atlas_uid017>=0) gpu_free(light_atlas_uid017);
    light_atlas_uid017=-1;
    if(light_uid017>=0) gpu_free(light_uid017);
    light_uid017=-1;
    light_uv017=NULL;
    light_loaded017=0;
    light_resident017=0;
}

static int light_side017(unsigned side){return side>=8 && side<=1024 && !(side&(side-1));}
static int light_page_ready017(unsigned page){return page && (light_loaded017&(1u<<(page-1)));}

static int read_light_header017(const Source500 *file,size_t pos,unsigned faces){
    memset(&light_header017,0,sizeof light_header017);
    uint32_t header[3];
    if(!direct_read53d(file,pos,header,sizeof header) || memcmp(header,"LM17",4) ||
       header[1]>faces || header[1]>LIGHT_FACES017 || header[2]>LIGHT_PAGES017 || (header[1]&&!header[2])) return 0;
    light_header017.faces=header[1];light_header017.pages=header[2];
    light_header017.uv_offset=pos+sizeof header;
    pos=light_header017.uv_offset+12u*header[1];
    size_t bytes=0;
    for(unsigned i=0;i<header[2];i++){
        uint32_t side[2];
        if(!direct_read53d(file,pos,side,sizeof side) || !light_side017(side[0]) || !light_side017(side[1])) return 0;
        pos+=sizeof side;
        light_header017.page[i]=(LightPage017){side[0],side[1],pos};
        size_t area=side[0]*side[1];
        pos+=area/2;bytes+=area/2;
        if(bytes>LIGHT_DXT_BYTES017 || pos>file->length) return 0;
    }
    return pos==file->length;
}

#include "light-ubc-017.h"
