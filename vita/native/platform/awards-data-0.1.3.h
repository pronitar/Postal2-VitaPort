#ifndef P2_AWARDS_211_H
#define P2_AWARDS_211_H
#include <stddef.h>
typedef struct {
    char title[192], description[512];
    int unlocked, hidden, current, target;
    char key[96];
} Award211;
_Static_assert(sizeof(Award211)==816 && offsetof(Award211,key)==720, "Award211 ABI");
extern int awards_count211(int campaign);
extern int awards_get211(int campaign,int index,int english,Award211 *out);
extern int awards_pop211(int english,Award211 *out);
extern int awards_slot211(const char *key);

extern int awards_atlas013(unsigned char *rgba, size_t bytes);

/* The game packages are read once by the runtime.  Upload only if the
 * catalogue has an icon for this entry. No file opens inside the draw loop. */
static int awards_icon211(const char *key,int x,int y,int size){
    static vita2d_texture *sheet;
    static int attempted;
    const int slot=awards_slot211(key);
    if(slot<0||slot>=210||size<=0)return 0;
    if(!attempted){
        attempted=1;
        sheet=vita2d_create_empty_texture(512,1024);
        if(sheet){
            unsigned char *pixels=vita2d_texture_get_datap(sheet);
            if(!pixels||awards_atlas013(pixels,512u*1024u*4u)!=1){
                vita2d_free_texture(sheet);
                sheet=NULL;
            }else vita2d_texture_set_filters(sheet,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        }
    }
    if(!sheet)return 0;
    vita2d_draw_texture_part_scale(sheet,x,y,1+(slot%10)*48,1+(slot/10)*48,46,46,size/46.f,size/46.f);
    return 1;
}
#endif
