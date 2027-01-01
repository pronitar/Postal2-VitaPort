extern const char *root500(void);
typedef struct Stream53c Stream53c;
extern Stream53c *ui500_open(const char *,int,int);
extern size_t ui500_read(void *,size_t,size_t,Stream53c *);
extern void ui500_close(Stream53c *);
extern int ui500_ref(const char *,int,const char *,float *);
/* MONDAY33 */
#include "menu-palette-4.16.h"
/* Vita UI at native screen resolution. Original artwork is read only from the user's data folder. */
extern void audio_pause(int);
extern void menu_sfx41(int confirm);
static void menu_input_sfx41(unsigned press){
    if(press&(SCE_CTRL_CROSS|SCE_CTRL_CIRCLE|SCE_CTRL_SQUARE|SCE_CTRL_START))menu_sfx41(1);
    else if(press&(SCE_CTRL_UP|SCE_CTRL_DOWN|SCE_CTRL_LEFT|SCE_CTRL_RIGHT|SCE_CTRL_LTRIGGER|SCE_CTRL_RTRIGGER))menu_sfx41(0);
}
#define INK 0xff131110u
#define CREAM 0xffdee9f5u
#define FADE 0xffa6aeb8u
#define ACCENT 0xff3839e8u
#define HOT 0xff5eb9fdu
#define MINT 0xff9ed983u
static vita2d_texture *font21, *logo21, *map21;
static unsigned char advances[192], font_bits[512*384];
static int show_fps=0, sound_on=1, invert_y, audio_ok, map_day=-1, last_rendered_mode;
static Camera last_camera;
#define L27(ru,en) (english27?(en):(ru))
extern void audio_probe27(void),audio_language27(int),audio_volume27(int,int),audio_map_stop27(void);
extern void audio_channels48(int voices,int effects,int music);
static int dialog48=100,effects48=100,music48=100;
extern int audio_languages27(void);
extern unsigned audio_map27(const char*);
/* The settings file keeps physical gain in hundredths, independent of the UI scale. */
enum { LOOK_MIN020=25, LOOK_DEFAULT020=100, LOOK_MAX020=250 };
static int english27, voices27, languages27, reverse27, volume27=100, sensitivity27=LOOK_DEFAULT020, toggle27, crouched27;
static int sight27=1,style27=2,alpha27=90,shown27,intro27,level27=5,restore27,save27,brightness27=100;
// 0 follows the installation. 1/2 select RU/EN for port-specific UI only.
static int portLocale91; // override for this process only
static int legacyPortLocale91; // validated when reading a 29-field profile
static int portEnglish91(void){return portLocale91 ? portLocale91==2 : !!english27;}
#define PORT91(ru,en) (portEnglish91()?(en):(ru))
static int no_holidays600,two_weeks600,subtitles63,forced79;
extern int calendar79(void);
extern int holidays_unlocked79b(void);
static int unlocked79(void){return holidays_unlocked79b()!=0;}
static int active_holidays79b(void){return forced79 && unlocked79() ? forced79 & 63 : 0;}
static const char *unlock_hint79b(void){
    return english27 ? "Finish A Week in Paradise on Hestonworld." : "Пройдите «Неделю в Раю» на сложности «Мир Хестона».";
}
static int season_row79(void){
    // MenuStart and MenuStart_AWP exclude the menu-only April Fools holiday.
    int today=calendar79()|active_holidays79b();
    return today!=0 && !(today&4);
}
static int show_timer41,dirty_cfg27,autosave27=1,pick_weapon27,pick_item27,empty_switch27=1;
static uint32_t button_state21;
static const char *campaigns27[]={"POSTAL 2","Apocalypse Weekend","A Week in Paradise","Paradise Lost"};
static vita2d_texture *fancy27;
static unsigned char widths27[192];
typedef struct { char name[32]; float x0,y0,u0,v0,x1,y1,u1,v1; } MapRef;
static MapRef refs21[96];
static unsigned ref_count;
static void solid(int x,int y,int w,int h,uint32_t color){
    vita2d_draw_rectangle(x,y,w,h,color);
}
static unsigned glyph(const char **p) {
    unsigned cp=(unsigned char)*(*p)++;
    if(cp>=0xc2&&cp<=0xf4){
        int n=cp<0xe0?1:cp<0xf0?2:3;
        cp&=0x7fu>>(n+1);
        for(int i=0;i<n;i++){
            unsigned next=(unsigned char)**p;
            if((next&0xc0)!=0x80)return 31;
            cp=(cp<<6)|(next&63);
            (*p)++;
        }
    }
    if((cp>=0x2010&&cp<=0x2015)||cp==0x2212)return '-'-32;
    if(cp==0xa0||cp==0x202f)return 0;
    if(cp==0x2018||cp==0x2019)return 7;
    if(cp>=0x201c&&cp<=0x201e)return 2;
    if(cp>=32 && cp<=126)return cp-32;
    if(cp==171||cp==187)return 2;
    if(cp>=1040 && cp<=1103)return cp-1040+95;
    if(cp==1025)return 95+(1045-1040); // Ё -> Е
    if(cp==1105)return 95+(1077-1040); // ё -> е
    return 31;
}
static void drawtext27(vita2d_texture *texture,const unsigned char *widths,float x,float y,float size,uint32_t color,const char *s){
    if(!texture||!s)return;
    const float scale=size/23.f;
    unsigned chars=0; const char *scan=s;
    while(*scan && chars<112){glyph(&scan);chars++;}
    if(!chars||vita2d_pool_free_space()<chars*120+64)return;
    vita2d_texture_vertex *v=vita2d_pool_memalign(chars*120,16);
    if(!v)return;
    unsigned n=0;
    for(unsigned i=0;i<chars;i++){
        unsigned ch=glyph(&s);
        if(x+widths[ch]*scale>952)break;
        if(ch){
            float left=x-scale,top=y,side=32*scale;
            float u=(ch%16)/16.f,w=(ch/16)/12.f;
            const unsigned ix[6]={0,1,2,2,1,3};
            for(int j=0;j<6;j++){
                unsigned k=ix[j],a=k&1,b=k>>1;
                v[n++]=(vita2d_texture_vertex){left+a*side,top+b*side,.5f,u+a/16.f,w+b/12.f};
            }
        }
        x+=widths[ch]*scale;
    }
    if(n)vita2d_draw_array_textured(texture,SCE_GXM_PRIMITIVE_TRIANGLES,v,n,color);
}
static void ui_text(float x,float y,float size,uint32_t color,const char *s){
    drawtext27(fancy27?fancy27:font21,fancy27?widths27:advances,x,y,size,color,s);
}
static void caption27(float x,float y,float size,float limit,float anchor,uint32_t color,const char *s,int fancy){
    vita2d_texture *texture=fancy&&fancy27?fancy27:font21;
    const unsigned char *width=texture==font21?advances:widths27;
    float span=0;
    for(const char *p=s;*p;)span+=width[glyph(&p)];
    if(span<=0)return;
    size=fminf(size,limit*23.f/span);
    x-=anchor*span*size/23.f;
    float off=fancy?(size>31?2.f:size>21?1.5f:1.f):1.f;
    if(fancy&&(color==MENU_IDLE47||color==MENU_FOCUS47))drawtext27(texture,width,x-.65f,y-.65f,size,MENU_EDGE47,s);
    drawtext27(texture,width,x+off,y+off,size,0xff0a0a0a,s);
    drawtext27(texture,width,x,y,size,color,s);
}
#include "menu-text-4.19.h"

static void release_menu_font419(void){
    if(!plain418||plain418==plain65)return;
    vita2d_wait_rendering_done();
    vita2d_free_texture(plain418);
    plain418=NULL;
}
// FontInfo.GetFont(0,true,544*1.6) = P2Fonts.Plain15. Keep the
// existing Fancy15 and Plain19 slots independent. Load once during UI init.
static vita2d_texture *plain93c;
static unsigned char advances93c[192];
static void load_plain93c(void){
    if(plain93c)return;
    Stream53c *stream=ui500_open(root500(),15,115);
    if(!stream)return;
    int ok=ui500_read(advances93c,1,sizeof advances93c,stream)==sizeof advances93c &&
           ui500_read(font_bits,1,sizeof font_bits,stream)==sizeof font_bits;
    ui500_close(stream);
    if(!ok||!advances93c[0])return;
    plain93c=vita2d_create_empty_texture(512,384);
    if(!plain93c)return;
    // Match the native menu atlas. U8_111R was opaque in the Vulkan test.
    uint32_t *pixels=vita2d_texture_get_datap(plain93c);
    for(unsigned n=0;n<sizeof font_bits;n++)pixels[n]=0xffffffu|((uint32_t)font_bits[n]<<24);
    vita2d_texture_set_filters(plain93c,SCE_GXM_TEXTURE_FILTER_POINT,SCE_GXM_TEXTURE_FILTER_POINT);
    runtime_console_line("UI93C P2Fonts.Plain15");
}
static void hud_down_key010b(float x,float y,float scale){
    const uint32_t ink=0xff252525u;
    const float side=19.f*scale;
    const float cx=x+side*.5f;
    vita2d_draw_rectangle(x,y,side,side,0xffd6d6d6u);
    vita2d_draw_rectangle(x+scale,y+scale,side-2.f*scale,side-2.f*scale,0xfffefefeu);
    vita2d_draw_rectangle(x+2.f*scale,y+2.f*scale,side-4.f*scale,side-4.f*scale,0xfff5f5f5u);
    vita2d_draw_rectangle(cx-scale,y+5.f*scale,2.f*scale,6.f*scale,ink);
    for(unsigned row=0;row<4;row++){
        const float half=(4.f-row)*scale;
        vita2d_draw_rectangle(cx-half,y+(10.f+row)*scale,2.f*half,scale,ink);
    }
}
static int hud_hint_draw010b(float right,float y,const char *s,const char *button){
    vita2d_texture *tex=plain93c;
    const unsigned char *width=advances93c;
    float size=23.f; // drawtext27 divides by 23. Keep native pixel advances.
    if(tex)for(const char *p=s;*p;)if(!width[glyph(&p)]){tex=NULL;break;}
    if(!tex){
        tex=plain65?plain65:font21;
        width=plain65?widths65:advances;
        size=19.f;
    }
    float span=0;
    for(const char *p=s;*p;)span+=width[glyph(&p)];
    if(span<=0)return 0;
    size=fminf(size,(right-8.f)*23.f/span);
    const float scale=size/23.f;
    const float space=width[0]*scale;
    const float reserve=4.f*space;
    float key_scale=scale;
    if(button){
        if(!plain93c||tex!=plain93c)return 0;
        // Keep the four-space text advance. Only the button may extend into
        // the adjacent spaces, equally on both sides of the original center.
        const char *before=button,*after=button+4;
        while(before>s&&before[-1]==' ')before--;
        while(*after==' ')after++;
        const float side_spaces=fminf((float)(button-before),(float)(after-button-4));
        const float available=reserve+2.f*side_spaces*space-2.f*scale;
        key_scale=fminf(scale,available/19.f);
        if(19.f*key_scale<11.f)return 0;
    }
    const float x=floorf(right-span*size/23.f);
    drawtext27(tex,width,x+1,y+1,size,0xb4191919u,s);
    drawtext27(tex,width,x,y,size,0xff0a0ab4u,s);
    if(button){
        unsigned prefix=0;
        for(const char *p=s;p<button;)prefix+=width[glyph(&p)];
        const float center=x+prefix*scale+reserve*.5f;
        hud_down_key010b(roundf(center-9.5f*key_scale),y+2.f*scale,key_scale);
    }
    return 1;
}
static void hud_hint010b(float right,float y,const char *s){
    (void)hud_hint_draw010b(right,y,s,NULL);
}
static void inventory_hint93c(int row,const char *s){
    // P2HUD.DrawInventory: section 0, icon 1.
    const float side=128.f*(544.f*4.f/3.f)/1024.f;
    const float right=960.f*.935f-side*.5f+side/7.f;
    const float y=floorf(544.f*(.270f+(row?-.010f:-.035f)));
    hud_hint010b(right,y,s);
}
static int ui_init(void){
    FILE *f=fopen("app0:font21.bin","rb");
    if(!f)return 0;
    int ok=fread(advances,1,192,f)==192 && fread(font_bits,1,sizeof font_bits,f)==sizeof font_bits;
    fclose(f);
    if(!ok)return 0;
    font21=vita2d_create_empty_texture(512,384);
    if(!font21)return 0;
    uint32_t *p=vita2d_texture_get_datap(font21);
    for(unsigned i=0;i<sizeof font_bits;i++)p[i]=0x00ffffffu|((uint32_t)font_bits[i]<<24);
    vita2d_texture_set_filters(font21,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    Stream53c *native=ui500_open(root500(),15,0);
    if(native){
        if(ui500_read(widths27,1,192,native)==192&&ui500_read(font_bits,1,sizeof font_bits,native)==sizeof font_bits){
            for(unsigned g=0;g<192;g++)if(!widths27[g]){
                widths27[g]=advances[g];
                for(int line=0;line<32;line++)for(int x=0;x<32;x++){
                    unsigned index=((g/16)*32+line)*512+(g%16)*32+x;
                    font_bits[index]=p[index]>>24;
                }
            }
            fancy27=vita2d_create_empty_texture(512,384);
            if(fancy27){
                uint32_t *fp=vita2d_texture_get_datap(fancy27);
                for(unsigned i=0;i<sizeof font_bits;i++)fp[i]=0x00ffffffu|((uint32_t)font_bits[i]<<24);
                vita2d_texture_set_filters(fancy27,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
            }
        }
        ui500_close(native);
    }
    load_plain418();
    load_plain93c();
    return 1;
}
static void load_logo51(void){
    if(logo21)return;
    void *logo=ui500_open(root500(),2,0);
    if(logo){
        logo21=vita2d_create_empty_texture(1024,256);
        if(logo21 && ui500_read(vita2d_texture_get_datap(logo21),1,1048576,logo)!=1048576){
            vita2d_free_texture(logo21);logo21=NULL;
        }
        ui500_close(logo);
    }

}
static int ui_read_map(int day){
    static int loaded_campaign=-1;
    static char level[49];
    if(campaign27==1||day<0||day>4){map_day=-1;ref_count=0;return 0;}
    const int pl=campaign27==3;
    if(map_day!=day||loaded_campaign!=campaign27||!map21){
        map_day=-1;ref_count=0;level[0]=0;
        void *f=ui500_open(root500(),pl?6:5,day);
        if(!f)return 0;
        if(!map21){
            map21=vita2d_create_empty_texture_format(1024,1024,SCE_GXM_TEXTURE_FORMAT_R5G6B5);
            if(map21)vita2d_texture_set_filters(map21,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        }
        int ok=map21 && ui500_read(vita2d_texture_get_datap(map21),1,2097152,f)==2097152;
        ui500_close(f);
        if(!ok)return 0;
        loaded_campaign=campaign27;map_day=day;
    }
    if(strcasecmp(level,map_name)){
        ref_count=0;
        snprintf(level,sizeof level,"%.48s",map_name);
        float pair[8];
        if(ui500_ref(root500(),pl,level,pair)){
            _Static_assert(sizeof(MapRef)==64,"MapRef ABI");
            snprintf(refs21[0].name,32,"%.31s",level);
            memcpy(&refs21[0].x0,pair,sizeof pair);
            ref_count=1;
        }
    }
    return 1;
}
static int marker21(float *u,float *v,float *angle){
    for(unsigned i=0;i<ref_count;i++){
        MapRef *r=refs21+i;
        if(strncasecmp(map_name,r->name,32))continue;
        float dx=r->x1-r->x0,dy=r->y1-r->y0,du=r->u1-r->u0,dv=r->v1-r->v0;
        float d=dx*dx+dy*dy;
        if(d<1e-4f)continue;
        float a=(dx*du+dy*dv)/d,b=(dx*dv-dy*du)/d;
        float x=last_camera.feet.x-r->x0,y=last_camera.feet.y-r->y0;
        *u=r->u0+a*x-b*y; *v=r->v0+b*x+a*y;
        *angle=last_camera.yaw+atan2f(b,a);
        return isfinite(*angle)&&*u>=0&&*u<1024&&*v>=0&&*v<1024;
    }
    return 0;
}
static const char *task21(const char *s){
    if(english27)return s;
    if(!strcmp(s,"Get Paycheck"))return "Получить зарплату";
    if(!strcmp(s,"Cash Paycheck"))return "Обналичить чек";
    if(!strcmp(s,"Get Milk"))return "Купить молоко";
    if(!strcmp(s,"Ask About Champ"))return "Расспросить о Чампе";
    if(!strcmp(s,"Check Kennels"))return "Проверить приют";
    if(!strcmp(s,"Eat"))return "Поесть";
    if(!strcmp(s,"Talk To Krotchy"))return "Поговорить с Кротчи";
    if(!strcmp(s,"Saturday Errand"))return "Поручение на субботу";
    return s;
}
static const char *day21(int day){
    static const char *days[]={"Понедельник","Вторник","Среда","Четверг","Пятница","Суббота","Воскресенье"};
    static const char *en[]={"Monday","Tuesday","Wednesday","Thursday","Friday","Saturday","Sunday"};
    if(campaign27==1&&day<=1)day+=5;
    return day>=0&&day<7?(english27?en[day]:days[day]):L27("Поручения","Errands");
}
static void finish21(int wait){
    vita2d_end_drawing();vita2d_swap_buffers();
    if(wait)vita2d_wait_rendering_done();
}

#include "reticle-2.7.c"
#include "reticle-cache-2.7.c"
#include "art-4.19.h"
static double timer_seconds41;
unsigned timer41_millis(void){
    return timer_seconds41>=4294967.0?4294967000u:(unsigned)(timer_seconds41*1000.+0.5);
}
void timer41_restore(unsigned ms){timer_seconds41=(double)ms/1000.;}
void timer41_step(float dt){
    if(dt>0 && dt<60)timer_seconds41+=dt;
}
void timer41_draw(void){
    if(!show_timer41)return;
    unsigned t=(unsigned)timer_seconds41;
    char time[32];
    snprintf(time,sizeof time,"%02u:%02u:%02u",t/3600,t/60%60,t%60);
    solid(410,8,140,30,0x77000000);
    caption27(480,11,20,134,.5f,CREAM,time,1);
}
extern int awards_reset41(void);
#include "hud-5.0.c"
static void open_map41(void){hud22.pending=2;}
void scene_save_notice41(int code){
    if(code==3){scene_notice(L27("Ошибка автосохранения","Autosave failed"));return;}
    if(code==1)audio_pause(!sound_on);
    scene_notice(code==2?
        L27("Переход не удался. X - повторить, START - в меню","Travel failed. X to retry, START for menu"):
        L27("Не удалось прочитать сохранение","Cannot read save"));
}
static int step_campaign51(int current,int dir,int count){
    for(int i=0;i<count;i++){
        current=(current+count+dir)%count;
        if(current==count-1||(current==4?(boot_available51(2)&&boot_available51(3)):boot_available51(current)))return current;
    }
    return 0;
}
#include "frontend-menu-5.1.c"
#include "style-4.18.c"
#include "loading-4.16.inc"
#include "map-4.16.inc"
static char comment68[12][144];
static unsigned pending68map;
static int map_music0111;
void scene_map_music0111(void){map_music0111=1;}
static uint64_t next68map,start68map;
void scene_reveal68(int i,const char *path){
    if(i<0||i>=12)return;
    snprintf(comment68[i],sizeof comment68[i],"%s",path);
    pending68map|=1u<<i;
}
static void reset_map68(void){
    pending68map=0;next68map=start68map=0;writing27=-1;ink27=1.f;
}
static int reveal_map68(uint64_t now){
    if(!pending68map&&writing27<0)return 0;
    if(now>=next68map){
        if(!pending68map){reset_map68();return 1;}
        int n=__builtin_ctz(pending68map);
        pending68map&=~(1u<<n);
        writing27=n;start68map=now;
        unsigned length=0;
        if(sound_on&&volume27){
            if(comment68[n][0])length=audio_map27(comment68[n]);
            audio_check33();
        }
        next68map=now+1000ULL*(length>900?length+420:1320);
    }
    float before=ink27;
    ink27=clamp((float)(now-start68map)/850000.f,0.f,1.f);
    return before!=ink27||now==start68map;
}
static void world21(void){
    const float area=1024.f,sw=544.f*4.f/3.f,sh=544.f,left=(960.f-sw)*.5f;
    const float x=0,y=0;
    float pu,pv,yaw;
    int pos=marker21(&pu,&pv,&yaw);
    begin(NULL,960,544,0xff000000);
    if(map21 && map_day>=0) {
        vita2d_draw_texture_part_scale(map21,left,0,x,y,area,area,sw/area,sh/area);
        if(writing33>=0)opening_marks33(sw/area,sh/area);
        else mission_map22(x,y,sw/area,sh/area);
        if(writing33<0 && pos && pu>=x&&pu<=x+area&&pv>=y&&pv<=y+area){
            float a=left+(pu-x)*sw/area,b=(pv-y)*sh/area;
            arrow33(a,b,yaw,sw,sh);
        }
        solid(0,0,117,544,0xff000000);solid(843,0,117,544,0xff000000);
    }else ui_text(60,230,22,CREAM,L27("Нет данных карты","Map unavailable"));
    finish21(1);
}
enum Screen21 { WARNING21, MAIN21, PAUSE21, CONTROLS21, SETUP21, EXIT21, MAP21, PAPER22, STATS22,
    SAVES22, WRITE27, OVERWRITE27, PICK27, START27, VIDEO27, SOUND27, GAME27, INPUT27, PERF27, SIGHT27, RESET27, CONFIRM28, AWARDS211, CHEATS212, CHEAT_WARN212, EXTRA_WARN212, ERASE41, HOLIDAYS79 };
static const char *why27;
static int *const settings27[]={&english27,&voices27,&mode,&show_fps,&invert_y,&sound_on,&reverse27,&volume27,&sensitivity27,&toggle27,&sight27,&style27,&alpha27,&level27,&brightness27,&shown27,&autosave27,&pick_weapon27,&pick_item27,&empty_switch27,&show_timer41,&dialog48,&effects48,&music48,&no_holidays600,&subtitles63,&enabled65,&forced79,&legacyPortLocale91};
static const int lower27[]={0,0,0,0,0,0,0,0,LOOK_MIN020,0,0,1,0,0,50,0,0,0,0,0,0,0,0,0,0,0,0,0,0};
static const int upper27[]={1,1,3,1,1,1,1,100,LOOK_MAX020,1,1,17,100,15,150,1,1,1,1,1,1,100,100,100,1,1,1,63,2};
static const int default27[]={0,0,3,0,0,1,0,100,LOOK_DEFAULT020,0,1,2,90,5,100,1,1,0,0,1,0,100,100,100,0,0,0,0,0};
#define PREF27 "ux0:data/postal2-vita/settings48dev"
#define OLD_PREF41 "ux0:data/postal2-vita/settings41dev"
#define OLD_PREF29 "ux0:data/postal2-vita/settings29dev"
#define OLD_PREF28 "ux0:data/postal2-vita/settings28"
#define COUNT27(x) ((int)(sizeof(x)/sizeof((x)[0])))
enum { fields27=COUNT27(settings27),check27=fields27+1 };
_Static_assert(fields27==COUNT27(upper27)&&fields27==COUNT27(lower27)&&fields27==COUNT27(default27),"settings lengths");
static uint32_t hash27(uint32_t *p,int n){
    uint32_t h=2166136261U;
    for(int i=0;i<n;i++)h=(h^p[i])*16777619u;
    return h;
}
static int voiceLanguage85;
static void mixer27(void){
    english27=languages27==2;
    voices27=voiceLanguage85==2;
    audio_language27(voices27);
    audio_channels48(dialog48,effects48,music48);
    audio_volume27(sound_on?volume27:0,reverse27);
}
static int read_settings27(const char *file){
    FILE *f=fopen(file,"rb");if(!f)return 0;
    uint32_t v[check27+1];
    int count=fields27;
    if(strncmp(file,PREF27,strlen(PREF27))!=0)
        count=!strncmp(file,OLD_PREF41,strlen(OLD_PREF41))?21:20;
    size_t bytes91=fread(v,1,(count+2)*sizeof *v,f);
    size_t read600=bytes91/sizeof *v;
    if(count==fields27 && read600==30)count=28;
    if(count==fields27 && read600==29)count=27;
    if(count==fields27 && read600==28)count=26;
    if(count==fields27 && read600==27)count=25;
    if(count==fields27 && read600==26)count=24; // verified checksum of the previous layout below
    int ok=bytes91%sizeof *v==0&&read600==(size_t)(count+2)&&fgetc(f)==EOF&&!ferror(f);
    fclose(f);
    if(!ok||v[0]!=0x37325032||v[count+1]!=hash27(v,count+1))return 0;
    for(int i=0;i<count;i++)if(v[i+1]<(unsigned)lower27[i]||v[i+1]>(unsigned)upper27[i])return 0;
    for(int i=0;i<count;i++)*settings27[i]=(int)v[i+1];
    for(int i=count;i<fields27;i++)*settings27[i]=default27[i];
    // Keep the historical field and checksum layout for older profiles.
    // Do not rewrite an otherwise valid profile just to migrate this field.
    mode=3;
    if(count==20){autosave27=1;pick_item27=show_timer41=0;}
    if(count<28)dirty_cfg27=1;
    return 1;
}
static void store27(void){
    if(!dirty_cfg27)return;
    uint32_t v[check27+1]={0x37325032};
    // The final field is accepted from old profiles but is no longer saved.
    const int count91=fields27-1;
    for(int i=0;i<count91;i++)v[i+1]=*settings27[i];
    v[count91+1]=hash27(v,count91+1);
    FILE *f=fopen(PREF27 ".tmp","wb");int ok=0;
    if(f){ok=fwrite(v,4,count91+2,f)==(size_t)(count91+2);if(fclose(f))ok=0;}
    if(ok){
        f=fopen(PREF27 ".bin","rb");
        if(f){fclose(f);remove(PREF27 ".bak");if(rename(PREF27 ".bin",PREF27 ".bak"))ok=0;}
        if(ok && rename(PREF27 ".tmp",PREF27 ".bin")){rename(PREF27 ".bak",PREF27 ".bin");ok=0;}
    }
    if(!ok){runtime_console_line("WARNING: cannot store settings48dev.bin");why27=L27("Параметры не сохранены","Settings not saved");}
    else dirty_cfg27=0;
}
static int exists27(const char *);
static int bank_language85(const char *file,long ru,long en);
#include "controls-5.7.c"
#include "modes-5.3.inc"
static const char *portSwitch91(int yes){return yes?PORT91("Вкл","On"):PORT91("Выкл","Off");}
static const char *switch27(int yes);
extern void scene_notice(const char *);
#include "slots-4.16.h"
extern int pc_slot510(const char *,int,int,unsigned char *);
typedef struct {int number;unsigned char map[49];} PCSlot510;
static PCSlot510 pc_files510[22];
static int pc_count510,pc_index510;
static void pc_scan510(void){
    pc_count510=pc_index510=0;
    if(boot_version51()!=5100)return;
    for(int n=0;n<22;n++){
        PCSlot510 *slot=&pc_files510[pc_count510];
        if(pc_slot510(root500(),campaign27,n,slot->map)){
            slot->number=n;
            pc_count510++;
        }
    }
}

static Slot47 menu_slots47[4];
static int menu_states47[4];
/* Refresh on entry and after changing the campaign. Do not query the card
   on every frame of the animated frontend, nor when counting menu rows. */
static void read_menu_slots47(void){
    for(int i=0;i<4;i++)
        menu_states47[i]=slot_read47(campaign27,i+1,english27,&menu_slots47[i]);
}
extern void pc_labels511(const char *,int,unsigned char *,unsigned char *,unsigned char *);
static unsigned char captions511[22][224],days511[22],dates517[22][40];
static void restore_card511(int slot){
    pc_labels511(root500(),campaign27==3,&captions511[0][0],days511,&dates517[0][0]);
    int day=(slot>=100&&slot<=121)?days511[slot-100]:0;
    begin_day34(day);
    if(day&&day<=7)card_shown219=saved_card413(week_card600(),loading_day219);
}
static int day_choice86;
static void start_card413(int start_day){
    if(restore27)restore_card511(restore27);
    else{
        begin_day34(start_day?start_day+(campaign27==3&&two_weeks600?7:0):day_choice86+1);
        LOAD_LOG31("day card enter");
        line21(campaigns27[campaign27],0);
    }
    initial_progress48(restore27!=0);
}
#include "menu-theme-4.18.h"
extern int pc_slot510(const char *,int,int,unsigned char *);
typedef struct { int status; unsigned char map[49]; } Slot511;
static Slot511 slots511[22];
extern void pc_labels511(const char *,int,unsigned char *,unsigned char *,unsigned char *);

static int32_t stamp65[22];
static char strings65[10][256];
static unsigned char maps65[22][49];
static int order65[22],special65;
extern void pc_menu65(const char *,int,unsigned char *,int32_t *,char *,const unsigned char *);
static const char *word65(int i,const char *fallback){return strings65[i][0]?strings65[i]:fallback;}
static void sort_slots0112b(int start,int end){
    // Shell.MenuLoadSave.HorrorSortSlots, with bSortSlotsAscending=false.
    // The moving index advances even when an entry was moved out of its way.
    for(int from=start;from<end;from++){
        int slot=order65[from],to=start;
        for(;to<end;to++){
            if(from!=to&&stamp65[slot]>=stamp65[order65[to]])break;
        }
        if(from<to)to--;
        if(to<from){
            memmove(&order65[to+1],&order65[to],(from-to)*sizeof order65[0]);
        }else if(to>from){
            memmove(&order65[from],&order65[from+1],(to-from)*sizeof order65[0]);
        }
        order65[to]=slot;
    }
}
static void scan511(void){
    pc_labels511(root500(),campaign27==3,&captions511[0][0],days511,&dates517[0][0]);
    for(int n=0;n<22;n++){
        Slot511 *s=&slots511[n];
        s->map[0]=0;
        s->status=pc_slot510(root500(),campaign27,n,s->map);
        memcpy(maps65[n],s->map,49);
    }
    pc_menu65(root500(),campaign27==3,&captions511[0][0],stamp65,&strings65[0][0],&maps65[0][0]);
    order65[0]=20;
    order65[1]=21;
    order65[2]=19;
    for(int i=0;i<19;i++)order65[i+3]=i;
    sort_slots0112b(0,3);
    sort_slots0112b(3,22);

    // Special rows are filtered after sorting. Manual rows keep their metadata
    // order even when their save file is missing.
    special65=0;
    for(int i=0;i<3;i++){
        int slot=order65[i];
        if(slots511[slot].status&&(slot!=21||autosave27))order65[special65++]=slot;
    }
    memmove(&order65[special65],&order65[3],19*sizeof order65[0]);
}
static int number511(int row,int writing){
    if(row<0)return -1;
    int i=row+(writing?special65:0);
    return i>=0&&i<19+special65?order65[i]:-1;
}
// Shell.MenuLoadSave requests F_FancyS. At 960x544 this maps to Fancy15.
#define SLOT_CHEAT66 ((MenuTextRole418)90)
#define SLOT_CHEAT_FOCUS66 ((MenuTextRole418)91)
static vita2d_texture *slotfont66;
static unsigned char slotwidth66[192];
static void loadslot66(void){
    static int attempted;
    if(attempted)return;
    attempted=1;
    Stream53c *f=ui500_open(root500(),15,15);
    if(!f)return;
    int ok=ui500_read(slotwidth66,1,192,f)==192&&ui500_read(font_bits,1,sizeof font_bits,f)==sizeof font_bits;
    ui500_close(f);if(!ok)return;
    const uint32_t *fallback=font21?vita2d_texture_get_datap(font21):NULL;
    for(int i=0;i<161;i++)if(!slotwidth66[i]||slotwidth66[i]>32){
        if(!fallback)return;
        slotwidth66[i]=(advances[i]+1)/2;
        for(int y=0;y<32;y++)for(int x=0;x<32;x++){
            unsigned base=(i/16)*32*512+(i%16)*32;
            font_bits[base+y*512+x]=(x<16&&y<16)?fallback[base+y*1024+2*x]>>24:0;
        }
    }
    slotfont66=vita2d_create_empty_texture(512,384);
    if(!slotfont66)return;
    uint32_t *p=vita2d_texture_get_datap(slotfont66);
    for(unsigned i=0;i<sizeof font_bits;i++)p[i]=0x00ffffffu|((uint32_t)font_bits[i]<<24);
    vita2d_texture_set_filters(slotfont66,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    runtime_console_line("SLOT66 P2Fonts.Fancy15");
}
static void slot66(float x,float y,float limit,float anchor,MenuTextRole418 role,const char *s){
    vita2d_texture *font=slotfont66?slotfont66:fancy27?fancy27:font21;
    const unsigned char *width=slotfont66?slotwidth66:fancy27?widths27:advances;
    float len=0;for(const char *p=s;*p;)len+=width[glyph(&p)];
    if(!len)return;
    float scale=fminf(slotfont66?1.f:.65f,limit/len);
    x=roundf(x-len*scale*anchor);
    drawtext27(font,width,x+1,y+1,scale*23,0xff000000u,s);
    uint32_t ink=role==SLOT_CHEAT_FOCUS66?0xff77ebfcu:role==SLOT_CHEAT66?0xff00c8ffu:
        role==MENU_TEXT_DENSE_SELECTED?MENU_FOCUS47:MENU_IDLE47;
    drawtext27(font,width,x,y,scale*23,ink,s);
}
static int list511(int live,int sel,int writing,int paint){
    int filter=!writing&&!live,total=19+(writing?0:special65)+filter;
    if(!paint)return total;
    // 5100 centres the whole list vertically. Titles on the left,
    // timestamp at the right edge, one blank line between groups.
    loadslot66();
    const int gap65=!writing&&special65?1:0;
    int y=(544-(total+gap65)*19-72)/2;
    if(y<3)y=3;
    shell_back212(live,2);
    menu_text418(480,y,26,812,.5f,MENU_TEXT_ACTION,word65(writing?0:1,writing?L27("Сохранить игру","Save Game"):L27("Загрузить игру","Load Game")));
    y+=32;
    int cheat65=0;
    for(int row=0;row<=total;row++,y+=19){
        if(gap65&&row==filter+special65)y+=19;
        MenuTextRole418 role=sel==row?MENU_TEXT_DENSE_SELECTED:MENU_TEXT_DENSE;
        if(filter&&row==0){
            slot66(108,y,362,0,role,L27("Папка сохранений","Save folder"));
            slot66(852,y,362,1,role,campaign27==3?"Paradise Lost":"POSTAL 2");
            continue;
        }
        if(row==total){menu_text418(480,y,18,742,.5f,sel==row?MENU_TEXT_SELECTED:MENU_TEXT_ACTION,L27("Назад","Back"));continue;}
        int n=number511(row-filter,writing);
        Slot511 *s=&slots511[n];
        const char *label=n>=19?word65(n-16,n==21?"<Auto Save>":n==20?"<Easy Save>":"<Checkpoint>"):"";
        char fallback[224];
        const char *value=s->status?L27("Ошибка чтения","Unreadable"):word65(2,L27("<пусто>","<empty>"));
        if(s->status>0){
            if(captions511[n][0])value=(char*)captions511[n];
            else{
                snprintf(fallback,sizeof fallback,"%s - %s",(char*)s->map,campaign_name413(s->status-1));
                value=fallback;
            }
        }
        char title[352];
        snprintf(title,sizeof title,"%s%s%s",label,label[0]?" ":"",value);
        const char *date=(const char*)dates517[n];
        if(s->status>0&&value[0]=='*'){
            role=sel==row?SLOT_CHEAT_FOCUS66:SLOT_CHEAT66;
            if(sel==row)cheat65=1;
        }
        if(s->status>0)slot66(852,y,162,1,role,date);
        slot66(108,y,570,0,role,title);
    }
    if(why27)menu_notice47(y,890,why27,1);
    else if(filter&&!sel)menu_hint47(y,890,L27("Влево и вправо — выбор папки игры или дополнения.","Left and Right select the game or expansion folder."));
    else {
        const char *help=word65(writing?6:7,writing
            ?L27("Выберите место для сохранения.","Save game to this slot.")
            :L27("Выберите сохранение для загрузки.","Load game from this slot."));
        if(cheat65)help=word65(8,english27
            ?"WARNING: Unlocking achievements has been disabled for this save.":help);
        caption27(480,y+3,15,890,.5f,0xffbbbbbb,help,0);
    }
    finish21(1);return total+1;
}



#include "menu-rows-8.2.h"
#include "sliders-0.1.2.h"
#include "modes-ui-4.16.c"
static int pending_load27, return_to_menu27;

void scene_world_ready29(void){
    audio_pause(!sound_on);
}
void scene_cheats_busy29(void){
    scene_notice(PORT91("Дождитесь управления героем","Wait for player control"));
}
#include "awards-ui-5.7.c"
#include "stats-3.0.c"
void scene_start600(int twp,int disabled){
    two_weeks600=!!twp;
    no_holidays600=!!disabled;
}
static int days86(void){
    static const int counts[]={5,2,7,7};
    return campaign27==3&&two_weeks600?14:counts[campaign27];
}
static int day_available86(void){
    return (unsigned)campaign27<4 && (access212&(4<<campaign27))!=0;
}
static int story_day86(void){
    if(restore27||!day_available86())return 0;
    return (unsigned)day_choice86<(unsigned)days86()?day_choice86:0;
}
int scene_settings27(int kind){
    if(kind==86)return story_day86();
    if(kind==79)return active_holidays79b();
    if(kind==7){int slot=pending_load27;pending_load27=0;if(slot)day_choice86=0;return slot;}
    if(kind==9){int show=return_to_menu27;return_to_menu27=0;return show;}
    if(kind==10){int q=mode_cmd212;mode_cmd212=0;return q;}
    if(kind==5)return ((two_weeks600&&campaign27==3)<<3)|(no_holidays600<<4)|(campaign27!=3&&classic28)|(skip28<<1)|((enhanced212&&level27<13&&!restore27)<<2);
    if(kind==0)return campaign27;
    if(kind==1)return level27;
    if(kind==2)return restore27;
    if(kind==4)return autosave27|(pick_weapon27<<1)|(pick_item27<<2)|(empty_switch27<<3)|(no_holidays600<<4)|(subtitles63<<5)|(english27<<6);
    int slot=save27;save27=0;return slot;
}
static int exists27(const char *path){
    FILE *f=fopen(path,"rb");if(!f)return 0;
    int ok=fgetc(f)!=EOF;
    fclose(f);return ok;
}
static int has_slot27(int slot){
    char path[96];
    snprintf(path,sizeof path,"ux0:data/postal2-vita/game/dev29-%d-%d.sav",campaign27,slot);
    if(exists27(path))return 1;
    strcpy(path+strlen(path)-3,"bak");
    return exists27(path);
}
static const char *switch27(int yes){return yes?L27("Вкл","On"):L27("Выкл","Off");}
/* One base address, no individually relocated pointers to option captions.
   Vita 3.1 crash: the Russian defaults pointer arrived 0x400000 below its string. */
/* Compact integer destinations and inline text avoid Vita data pointer relocations.
   Painting, help and button handling share the filtered list, including in pause. */
typedef struct { int action, main_only; char label[2][48]; } Option91;
static const Option91 options91[]={
    { GAME27,     0, {"Игра","Game"} },
    { INPUT27,    0, {"Управление","Controls"} },
    { VIDEO27,    0, {"Видео","Video"} },
    { SOUND27,    0, {"Аудио","Audio"} },
    { PERF27,     0, {"Оптимизация","Performance"} },
    { HOLIDAYS79, 1, {"Праздники","Holidays"} },
    { AWARDS211,  1, {"Достижения","Achievements"} },
    { RESET27,    0, {"По умолчанию","Restore Defaults"} }
};
_Static_assert(COUNT27(options91)+1<=MENU_OPTIONS79C,"Options and Back must fit together");
static int option_action91(int index,int live){
    for(int i=0;i<COUNT27(options91);i++){
        if(live&&options91[i].main_only)continue;
        if(!index--)return options91[i].action;
    }
    return -1; /* Back is handled by menu_tail47. */
}
static const char *option_help91(int action){
    switch(action){
    case GAME27: return L27("Настроить различные функции игры.","Configure gameplay settings.");
    case INPUT27: return L27("Настроить управление в игре.","Configure the controls.");
    case VIDEO27: return L27("Настроить графику в игре.","Adjust video settings.");
    case SOUND27: return L27("Настроить звук в игре.","Adjust audio settings.");
    case PERF27: return PORT91("Показать или скрыть счетчик FPS.","Show or hide the FPS counter.");
    case HOLIDAYS79: return unlocked79()?L27("Включить особые праздничные события в любое время!","Enable holiday events at any time!"):unlock_hint79b();
    case AWARDS211: return L27("Просмотреть супер-крутые достижения!","View your achievements!");
    case RESET27: return L27("Восстановить настройки по умолчанию.","Restore the default settings.");
    default: return NULL;
    }
}
/* Pre-5025 has no switch-on-item row. Input and help use one translation. */
static int game_row91(int row){return row>=3&&boot_version51()<5025?row+1:row;}
static const char *game_help91(int row){
    switch(game_row91(row)){
    case 0:return L27("Автоматически сохранять игру на каждом уровне.","Automatically save the game on each level.");
    case 1:return L27("Автоматически выбирать новое оружие при подборе.","Switch to newly picked up weapons.");
    case 2:return L27("Автоматически менять оружие, в котором кончились боеприпасы.","Switch weapons when you run out of ammo.");
    case 3:return L27("Автоматически выбирать в инвентаре последний взятый предмет.","Select the last item picked up.");
    case 4:return L27("Переключать кнопку приседания вместо удержания.","Press once to crouch and again to stand.");
    case 5:return L27("Настроить прицел в игре.","Adjust the aiming reticle.");
    case 6:return L27("Показывать время игры.","Display the game timer.");
    case 7:return PORT91("Выбирать оружие и предметы касанием экрана.","Select weapons and items using the touch screen.");
    default:return NULL;
    }
}
/* One row count for painting and navigation, including the automatic Back row. */
#include "pause-8.2.inc"
#include "difficulty-8.2.inc"
static int menu_tail47(int scr){
    return scr!=ERASE41&&scr!=MAIN21&&scr!=PAUSE21&&scr!=EXIT21&&scr!=RESET27&&scr!=OVERWRITE27&&scr!=CONFIRM28;
}
static int menu27(int scr,int sel,int live,int paint){
    if(scr==CONFIRM28)return difficulty_menu79h(sel,paint);
    if(scr==PAUSE21)return pause_menu79f(sel,paint);
    if(scr==EXIT21&&live)return pause_confirm79f(sel,paint);
    if(scr==MAIN21||scr==WARNING21){
        if(paint)front22(scr==WARNING21,sel);
        return scr==MAIN21?5:1;
    }
    if(scr==CONTROLS21){if(paint)guide_screen28(sel,!live);return 1;}
    if(scr==SAVES22||scr==WRITE27)return list511(live,sel,scr==WRITE27,paint);
    MenuRows47 rows=menu_rows79c(scr,sel);
    const char *title="";
    #define ROW27(ru,en) menu_add47(&rows,L27(ru,en))
    #define VAL27(s) menu_value47(&rows,(s))
    switch(scr){
    case PICK27:
        title=L27("Выбор режима игры","Select Game Mode");
        for(int i=0;i<4;i++)menu_add47(&rows,campaign28(i));
        if(boot_available51(2)&&boot_available51(3))ROW27("Две недели в Раю","Two Weeks in Paradise");
        break;
    case HOLIDAYS79:
        title=L27("Праздники","Holiday Overrides");
        ROW27("День Св. Валентина","Valentine's Day");VAL27(switch27(forced79&1));
        ROW27("День Св. Патрика","St. Patrick's Day");VAL27(switch27(forced79&2));
        ROW27("День дурака","April Fool's Day");VAL27(switch27(forced79&4));
        ROW27("Пасха","Easter");VAL27(switch27(forced79&8));
        ROW27("Хэллоуин","Halloween");VAL27(switch27(forced79&16));
        ROW27("Ночной режим","Night Mode");VAL27(switch27(forced79&32));
        break;
    case START27:
        return start_menu86(sel,paint);
    case SETUP21:
        title=L27("Опции","Options");
        for(int i=0;i<COUNT27(options91);i++){
            const Option91 *opt=&options91[i];
            if(live&&opt->main_only)continue;
            menu_add47(&rows,opt->action==HOLIDAYS79&&!unlocked79()?"??????????":opt->label[!!english27]);
        }
        break;
    case GAME27:
        title=L27("Игра","Game");
        ROW27("Автосохранение","Auto Save");VAL27(switch27(autosave27));
        ROW27("Автовыбор нового оружия","Switch on Weapon Pickup");VAL27(switch27(pick_weapon27));
        ROW27("Автосмена пустого оружия","Switch when Empty");VAL27(switch27(empty_switch27));
        if(boot_version51()>=5025){ROW27("Автовыбор нового инвентаря","Switch on Item Pickup");VAL27(switch27(pick_item27));}
        ROW27("Переключаемое приседание","Toggle Crouch");VAL27(switch27(toggle27));
        ROW27("Настройки прицела...","Reticle Settings...");
        ROW27("Таймер игры","Game Timer");VAL27(switch27(show_timer41));
        menu_add47(&rows,PORT91("Сенсорный инвентарь","Touch selectors"));VAL27(switch27(enabled65));break;
    case INPUT27:
        title=L27("Управление","Controls");
        menu_add47(&rows,PORT91("Раскладка PS Vita","PS Vita Controls"));ROW27("Чувствительность обзора","Look Sensitivity");
        ROW27("Инверсия обзора","Invert Look");VAL27(switch27(invert_y));break;
    case VIDEO27:
        title=L27("Видео","Video");
        ROW27("Яркость","Brightness");break;
    case SOUND27:
        title=L27("Аудио","Audio");
        ROW27("Звук","Audio");VAL27(audio_ok?switch27(sound_on):L27("Нет данных","No audio"));
        ROW27("Общая громкость","Master Volume");
        ROW27("Громкость голосов","Voice Volume");
        ROW27("Громкость эффектов","Effects Volume");
        ROW27("Громкость музыки","Music Volume");
        ROW27("Инверсия каналов","Reverse Stereo");VAL27(switch27(reverse27));
        ROW27("Субтитры","Subtitles");VAL27(switch27(subtitles63));break;
    case PERF27:
        title=L27("Оптимизация","Performance");
        menu_add47(&rows,PORT91("Показывать FPS","Show FPS"));VAL27(switch27(show_fps));break;
    case SIGHT27:
        title=L27("Настройки прицела","Reticle Settings");
        ROW27("Показывать прицел","Show Reticle");VAL27(switch27(sight27));
        ROW27("Тип прицела","Reticle Type");VAL27(reticle_name48(style27));
        ROW27("Интенсивность прицела","Reticle Intensity");break;
    case WRITE27: case SAVES22:
        title=scr==SAVES22?L27("Загрузить игру","Load Game"):L27("Сохранить игру","Save Game");
        if(scr==SAVES22&&!live){ROW27("Кампания","Campaign");VAL27(campaign28(campaign27));}
        if(scr==SAVES22&&!live&&pc_count510)ROW27("ПК","PC");
        for(int i=0;i<(scr==SAVES22?load_count413:3);i++){
            if(i==3){ROW27("Автосохранение","Auto Save");}
            if(i==0){ROW27("Слот 1","Slot 1");}
            if(i==1){ROW27("Слот 2","Slot 2");}
            if(i==2){ROW27("Слот 3","Slot 3");}
        }break;
    default:
        title=scr==ERASE41?L27("Сбросить достижения всех кампаний?","Reset achievements in all campaigns?"):
            scr==EXIT21&&live?L27("Выйти в меню без сохранения?","Return to menu without saving?"):
            scr==OVERWRITE27?L27("Перезаписать сохранение?","Overwrite save?"):
            scr==RESET27?L27("Вернуть исходные параметры?","Restore default settings?"):L27("Вы уверены, что хотите выйти?","Are you sure you want to quit?");
        ROW27("Нет","No");ROW27("Да","Yes");break;
    }
    #undef ROW27
    #undef VAL27
    if(!paint)return rows.total;
    #include "menu-paint-5.1.inc"
}
extern int warm_step49(void);
static uint64_t warning_start49;
static void read_profile53(void){
    if(!read_settings27(PREF27 ".bin")&&!read_settings27(PREF27 ".bak")&&
       !read_settings27(OLD_PREF41 ".bin")&&!read_settings27(OLD_PREF41 ".bak")){
        if(!read_settings27(OLD_PREF29 ".bin")&&!read_settings27(OLD_PREF29 ".bak")&&!read_settings27(OLD_PREF28 ".bin"))read_settings27(OLD_PREF28 ".bak");
    }
}
static const char *warning_root53;
static int initial53[fields27];
static void reload_profile53(void){
    if(warning_root53&&!strcmp(warning_root53,root500()))return;
    for(int i=0;i<fields27;i++)*settings27[i]=initial53[i];
    read_profile53();
}
static int bank_language85(const char *file,long ru,long en){
    char path[512];
    snprintf(path,sizeof path,"%s/%s",root500(),file);
    FILE *f=fopen(path,"rb");
    if(!f)return 0;
    long n=fseek(f,0,SEEK_END)==0?ftell(f):-1;
    fclose(f);
    return n==ru?1:n==en?2:0;
}
static int voice_language85(void){
    int lang=bank_language85("Sounds/DudeDialog.uax",62076001L,50438071L);
    return lang?lang:bank_language85("Sounds/Movies.uax",14671399L,19083026L);
}
// Steam uses Language=int for both supported languages. Read the actual menu
// label, accepting UTF-16LE and UTF-8, including ASCII English releases.
static int menu_language85(const unsigned char *data,size_t n){
    const char key[]="NewGameText";
    int wide=n>=2&&data[0]==255&&data[1]==254;
    size_t i=wide?2:0;
    while(i<n){
        char line[256];size_t used=0;
        while(i<n){
            unsigned cp=data[i++];
            if(wide){
                if(i==n)break;
                cp|=(unsigned)data[i++]<<8;
            }
            if(cp==10)break;
            if(used+1>=sizeof line)continue;
            if(cp==' '||cp==9||cp==13||cp=='"')continue;
            if(wide&&cp>=0x400&&cp<=0x4ff)cp=1;
            line[used++]=cp<256?(char)cp:'?';
        }
        line[used]=0;
        if(strncasecmp(line,key,sizeof key-1)||line[sizeof key-1]!='=')continue;
        const char *value=line+sizeof key;
        if(!strcasecmp(value,"NewGame"))return 2;
        if(wide&&strchr(value,1))return 1;
        if(!wide)while(*value){if(glyph(&value)>=95)return 1;}
    }
    return 0;
}
static int text_language85(void){
    char path[512];
    snprintf(path,sizeof path,"%s/System/Shell.int",root500());
    FILE *f=fopen(path,"rb");
    if(f){
        // Some installations place MenuMain after tens of KiB of other sections.
        // Keep the 4 KiB fast path and the original BOM if we need the rest.
        unsigned char data[4096];
        size_t n=fread(data,1,sizeof data,f);
        int lang=menu_language85(data,n);
        if(!lang && n==sizeof data){
            const size_t limit=256*1024;
            unsigned char *buf=malloc(limit);
            if(buf){
                memcpy(buf,data,n);
                n+=fread(buf+n,1,limit-n,f);
                lang=menu_language85(buf,n);
                free(buf);
            }
        }
        fclose(f);
        if(lang)return lang;
    }
    return bank_language85("System/GameTypes.int",29162L,13375L);
}
static void show_warning49(void){
    warning_root53=root500();
    for(int i=0;i<fields27;i++)initial53[i]=*settings27[i];
    read_profile53();
    int lang=text_language85();
    if(lang)english27=lang==2;
    front22(1,0);
    warning_start49=sceKernelGetProcessTimeWide();
}
#include "startup-5.16.inc"
static void credits79b(void){
    front_back25();
    solid(0,0,960,544,0xb0000000);
    vita2d_texture *brand=fe22.pic[2]?fe22.pic[2]:logo21;
    const unsigned paper=0xffe6f3ff, ink=0xffa6bbce;
    if(brand){
        float w=vita2d_texture_get_width(brand),h=vita2d_texture_get_height(brand);
        float zoom=fminf(305.f/w,135.f/h);
        vita2d_draw_texture_scale(brand,211.f-.5f*w*zoom,138.f-.5f*h*zoom,zoom,zoom);
    }else panel_text79f(211,106,46,325,.5f,MENU_FOCUS47,"POSTAL 2",1);
    panel_text79f(211,224,19,322,.5f,ink,PORT91("Создатель порта","Port by"),0);
    panel_text79f(211,247,40,326,.5f,paper,"pronitar",1);
    panel_text79f(211,330,21,328,.5f,paper,"Telegram   @pronitar",0);
    panel_text79f(211,361,21,318,.5f,paper,"pronitar.ru",0);
    panel_text79f(438,47,37,478,0,MENU_FOCUS47,PORT91("Благодарности","Credits"),1);
    const char *roles[]={"POSTAL 2","P2Reimplemented 0.5.1",
        PORT91("Русификатор","Russian translation"),"xPatch",PORT91("Инструменты и библиотеки","Tools and libraries")};
    const char *people[]={"Running With Scissors","p2HookedDev","Fulmen (Steam)",
        "Mr Chrzan, Man Fixan Inc.","VitaSDK, vita2d, Rust, Lewton, Ogg"};
    for(int i=0;i<5;i++){
        panel_text79f(440,110+70*i,17,475,0,ink,roles[i],0);
        panel_text79f(440,131+70*i,23,475,0,paper,people[i],0);
    }
    panel_text79f(480,475,28,400,.5f,MENU_FOCUS47,PORT91("Назад","Back"),1);
}
static void info74(int about){
    if(!about){status_window79e();return;}
    unsigned last=~0u;int armed=0;
    begin(NULL,960,544,0xff0f0d0e);
    credits79b();
    finish21(1);
    for(;;){
        sceDisplayWaitVblankStart();
        SceCtrlData p={0};if(sceCtrlPeekBufferPositive(0,&p,1)<=0)continue;
        unsigned hit=p.buttons&~last;last=p.buttons;
        int x=0,y=0,c=menu_contact29(&x,&y),tap=c==1&&armed;armed=c==0;
        if(hit&(SCE_CTRL_CIRCLE|SCE_CTRL_START|SCE_CTRL_CROSS)||(tap&&y>=438))break;
    }
    pad28_reset();
}
static int run_menu419(int first,int live){
    int drag012=-1;
    int armed74=0,check85=!live&&first==WARNING21;
    AwardNav211 awards={0};
    uint64_t warning_until=0;
    int warm49=0,proposed49=-1;
    int slot_campaign47=-1;
    if(first==STATS22)stats_start212();
    if(first==MAIN21&&!live)restore_theme414();
    int scr=first,sel=0,depth=0,parent[8],last[8],dirty=1,slot=0;
    if(first==WARNING21 && warning_start49){
        warning_until=warning_start49+3000000ULL;
        warning_start49=0;
        dirty=0;
    }
    SceCtrlData pad={.lx=128,.ly=128};
    if(live)audio_pause(1);
    vita2d_wait_rendering_done();
    if(first==PAPER22){read_paper22(game.day);if(sound_on&&volume27)audio_paper34();}
    if(first==MAP21){
        extern void audio_map_begin415(void);
        const int ready=ui_read_map(game.day);
        if(ready&&map_music0111&&sound_on&&volume27)audio_music34(1);
        map_music0111=0;
        audio_map_begin415();
    }
    sceCtrlPeekBufferPositive(0,&pad,1);
    uint32_t was=pad.buttons;
    why27=NULL;
    #define PUSH27(dst,idx) do{if(depth<8){parent[depth]=scr;last[depth++]=sel;scr=(dst);sel=(idx);}}while(0)
    #define POP27() do{if(depth){--depth;scr=parent[depth];sel=last[depth];}}while(0)
    for(;;){
        if(scr==SAVES22||scr==WRITE27){
            if(slot_campaign47!=campaign27){
                scan511();
                slot_campaign47=campaign27;
                dirty=1;
            }
        }else slot_campaign47=-1;
        if(scr==MAP21&&reveal_map68(sceKernelGetProcessTimeWide()))dirty=1;
        if(scr==STATS22&&stats_animating212())dirty=1;
        if(dirty||(!live&&scr!=WARNING21&&scr!=CONTROLS21)){
            if(scr==MAP21)world21();
            else if(scr==PAPER22)document22();
            else if(scr==STATS22)stats_paint212();
            else if(scr==CHEATS212||scr==CHEAT_WARN212||scr==EXTRA_WARN212)mode_paint212(scr,sel,live);
            else if(scr==AWARDS211)awards_paint211(&awards,live);
            else if(scr==CONTROLS21)guide_screen28(sel,depth&&parent[depth-1]==START27);
            else menu27(scr,sel,live,1);
            if(scr==WARNING21&&!warning_until)warning_until=sceKernelGetProcessTimeWide()+3000000ULL;
            dirty=0;
        }
        sceDisplayWaitVblankStart();
#ifdef P2_RESUME42
        if(resume_poll42()){release_guide28();return 0;}
#endif
        reap49();
        if(scr==WARNING21 && !warm49){
            launch_models512(campaign27==3);
            preload_menu514();
            extern void menu_warm83(void);
            if(campaign27!=3)menu_warm83();
            warm49=3;
            char log[100];
            snprintf(log,sizeof log,"TIMING49 warning_work_ms=%u hud=%d",
                (unsigned)(active_time71b(sceKernelGetProcessTimeWide()+3000000ULL-warning_until)/1000),hud22.sheet!=NULL);
            runtime_console_line(log);
        }
        if(!live&&scr==START27&&day_choice86&&proposed49!=-1){scene_cancel49();proposed49=-1;}
        if(!live && scr==START27 && !day_choice86 && proposed49!=(campaign27+4*skip28+8*two_weeks600)){
            proposed49=campaign27+4*skip28+8*two_weeks600;
            scene_hint49(campaign27==1?"hospital":campaign27==3&&!two_weeks600?(skip28?"pl-highlands":"pl-intro"):skip28?"suburbs-3":"intro",0);
        }
        if(!live&&scr==MAIN21&&proposed49!=-1){scene_cancel49();proposed49=-1;}
        int sampled=sceCtrlPeekBufferPositive(0,&pad,1)>0;
        if(scr==WARNING21&&warm49==3&&sceKernelGetProcessTimeWide()>=warning_until){
            if(sampled)was=pad.buttons;
            fe22.opening=fe22.state==1;
            fe22.start=0;
            scr=MAIN21;sel=0;dirty=1;continue;
        }
        if(!sampled)continue;
        uint32_t press=pad.buttons&~was;was=pad.buttons;
        if(!live&&scr==MAIN21&&fe22.opening){
            if(press&(SCE_CTRL_START|SCE_CTRL_CROSS|SCE_CTRL_CIRCLE)){
                fe22.opening=0;fe22.start=0;dirty=1;
            }
            continue;
        }
        if(!live&&scr==MAIN21){
            if(check85){
                check85=0;
                if(problems85(boot_version51(),xpatch79e(),addon79e(1),addon79e(3))){
                    runtime_console_line("STATUS85 automatic");
                    info74(0);armed74=0;
                    if(sceCtrlPeekBufferPositive(0,&pad,1)>0)was=pad.buttons;
                    dirty=1;continue;
                }
            }
            int x=0,y=0,c=menu_contact29(&x,&y),tap=c==1&&armed74;armed74=c==0;
            if(tap&&x>=833&&x<960&&y>=0&&y<58){
                const int next=x>=897;
                if(next==portEnglish91())continue;
                portLocale91=next==!!english27?0:(next?2:1);
                release_guide28();
                runtime_console_line(next?"PORT91 English":"PORT91 Russian");
                dirty=1;continue;
            }
            if(press&(SCE_CTRL_SELECT|SCE_CTRL_TRIANGLE)||(tap&&y>=482&&(x<320||x>=720))){
                info74((press&SCE_CTRL_TRIANGLE)||(tap&&x>=720));armed74=0;
                if(sceCtrlPeekBufferPositive(0,&pad,1)>0)was=pad.buttons;
                dirty=1;continue;
            }
            if(tap&&y<64&&x>=240&&x<720)press|=x<480?SCE_CTRL_LTRIGGER:SCE_CTRL_RTRIGGER;
        }else if(slider_page012(scr)){
            int x=0,y=0,c=menu_contact29(&x,&y);
            if(c==0){drag012=-1;armed74=1;}
            else if(c!=1||press){drag012=-1;armed74=0;}
            else{
                SliderAxis012 axis=slider_axis012(scr);
                if(armed74){
                    armed74=0;
                    int count=menu27(scr,sel,live,0)+menu_tail47(scr);
                    int step=option_step012(count),top=option_top012(count,step)+75+19;
                    int dy=y-top+step/2;
                    if(x>=axis.x-8&&x<axis.x+axis.w+8&&dy>=0&&dy<step*count)
                        drag012=dy/step;
                }
                Slider012 v=slider_for012(scr,drag012);
                if(v.value && (scr!=SOUND27||audio_ok)){
                    if(sel!=drag012){sel=drag012;dirty=1;why27=NULL;}
                    int next=slider_pick012(v,axis,x);
                    if(next!=*v.value){*v.value=next;dirty_cfg27=dirty=1;mixer27();}
                }
            }
        }else {drag012=-1;armed74=0;}
        if(sound_on&&volume27&&scr!=WARNING21)menu_input_sfx41(press);
        if(!live&&scr==MAIN21&&(press&(SCE_CTRL_LTRIGGER|SCE_CTRL_RTRIGGER))){
            change_theme414(press&SCE_CTRL_LTRIGGER?-1:1);
            dirty=1;continue;
        }
        int go=!!(press&SCE_CTRL_CROSS),back=!!(press&SCE_CTRL_CIRCLE);
        if(scr==START27&&list86>=0){
            if(!press)continue;
            dirty=1;why27=NULL;
            int day=start_action86(sel)==DAY86;
            int entries=day?days86():levels86();
            if(back)list86=-1;
            else if(go){
                if(day)set_day86(list86);
                else set_level86(list86);
                list86=-1;
                if(!day&&explain79h())PUSH27(CONFIRM28,0);
            }else if(press&(SCE_CTRL_UP|SCE_CTRL_LEFT))list86=(list86+entries-1)%entries;
            else if(press&(SCE_CTRL_DOWN|SCE_CTRL_RIGHT))list86=(list86+1)%entries;
            continue;
        }
        if(scr==CHEAT_WARN212||scr==EXTRA_WARN212){
            if(!press)continue;
            dirty=1;
            if(press&(SCE_CTRL_UP|SCE_CTRL_DOWN|SCE_CTRL_LEFT|SCE_CTRL_RIGHT))sel^=1;
            if(back||(go&&!sel)){POP27();continue;}
            if(go&&sel){
                if(scr==EXTRA_WARN212){enhanced212=1;POP27();}
                else{mode_cmd212=1;scr=CHEATS212;sel=cheat_page212=0;}
            }
            continue;
        }
        if(scr==CHEATS212){
            if(!press)continue;
            dirty=1;
            if(back||(press&SCE_CTRL_START)){
                if(mode_cmd212||(press&SCE_CTRL_START))break;
                POP27();continue;
            }
            int n=cheat_count212();
            if(press&SCE_CTRL_DOWN)sel=(sel+1)%n;
            if(press&SCE_CTRL_UP)sel=(sel+n-1)%n;
            if(press&(SCE_CTRL_LEFT|SCE_CTRL_RIGHT|SCE_CTRL_LTRIGGER|SCE_CTRL_RTRIGGER)){
                cheat_page212=(cheat_page212+((press&(SCE_CTRL_LEFT|SCE_CTRL_LTRIGGER))?2:1))%3;
                sel=0;
            }
            if(go){mode_cmd212=cheat_id212(sel);break;}
            continue;
        }
        if(scr==MAP21||scr==PAPER22){
            if(go||back||(press&(SCE_CTRL_SELECT|SCE_CTRL_START|SCE_CTRL_SQUARE))){
                if(first==MAP21||first==PAPER22)break;
                POP27();dirty=1;continue;
            }
            continue;
        }
        if(!press)continue;
        dirty=1;why27=NULL;
        if(scr==WARNING21)continue;
        if(scr==CONTROLS21){
            int starting=depth&&parent[depth-1]==START27;
            if(starting&&(press&(SCE_CTRL_UP|SCE_CTRL_DOWN|SCE_CTRL_LEFT|SCE_CTRL_RIGHT)))sel^=1;
            if(go||back||(press&SCE_CTRL_START)){
                release_guide28();
                if(starting&&!back&&sel==0){restore27=0;if(!shown27)shown27=dirty_cfg27=1;break;}
                POP27();
            }
            continue;
        }
        if(scr==AWARDS211){
            if(back&&!awards.details)POP27();
            else if((press&SCE_CTRL_SQUARE)&&!awards.details&&awards.count>0)PUSH27(ERASE41,0);
            else awards_input211(&awards,press);
            continue;
        }
        int count=menu27(scr,sel,live,0);
        int tail=menu_tail47(scr);
        int n=count+tail;
        int before=sel;
        if(press&SCE_CTRL_UP)sel=(sel+n-1)%n;
        if(press&SCE_CTRL_DOWN)sel=(sel+1)%n;
        if(scr==PICK27){
            if(press&SCE_CTRL_UP)sel=step_campaign51(before,-1,n);
            else if(press&SCE_CTRL_DOWN)sel=step_campaign51(before,1,n);
        }
        if(live&&scr==PAUSE21&&(press&SCE_CTRL_START))break;
        if(back||(go&&tail&&sel==count)){
            if(scr==START27){day_choice86=0;list86=-1;}
            store27();
            if(scr==PAUSE21)break;
            if(scr==MAIN21)PUSH27(EXIT21,0);
            else if(scr==CONFIRM28){runtime_console_line("DIFF79H return");POP27();sel=0;}
            else POP27();
            continue;
        }
        if(scr==START27&&before==0&&sel&&explain79h()){
            PUSH27(CONFIRM28,0);continue;
        }
        const int game_item51=scr==GAME27?game_row91(sel):sel;
        int d=(press&SCE_CTRL_LEFT)?-1:1;
        if(!go&&(!(press&(SCE_CTRL_LEFT|SCE_CTRL_RIGHT))||sel>=count))continue;
        if(scr==PICK27&&go){
            if((unsigned)sel>4||!boot_available51(sel==4?3:sel))continue;
            two_weeks600=sel==4;
            if(two_weeks600)sel=3;
            // scene_available resolves campaign-specific map directories.
            int previous422=campaign27;
            campaign27=sel;
            if(!can_start212(sel)){campaign27=previous422;continue;}
            if(campaign27==3&&level27>14)level27=14;
            enhanced212=classic28=skip28=0;load_difficulty79h(campaign27);
            no_holidays600=0;PUSH27(START27,0);
        }else if(scr==MAIN21&&go){
            if(sel==2&&boot_available51(3)){
                int old=campaign27;campaign27=3;two_weeks600=0;
                if(!can_start212(3)){campaign27=old;continue;}
                if(level27>14)level27=14;
                enhanced212=classic28=skip28=0;load_difficulty79h(campaign27);
                no_holidays600=0;PUSH27(START27,0);dirty=1;continue;
            }
            int dst[]={PICK27,SAVES22,AWARDS211,SETUP21,EXIT21};
            if(dst[sel]==AWARDS211)awards_select211(&awards,campaign27);
            if((sel==0||sel==1)&&!boot_available51(campaign27))campaign27=0;
            int next=dst[sel],row=sel==0?campaign27:0;PUSH27(next,row);
        }else if(scr==CONFIRM28&&go){
            int cancel=sel;POP27();
            if(cancel){set_level86(0);accepted28=0;sel=0;}
            runtime_console_line(cancel?"DIFF79H reset=0":"DIFF79H accept");
        }else if(scr==START27){
            if(go&&start_action86(sel)==PLAY86&&day_choice86){
                restore27=0;
                break;
            }
            switch(start_action86(sel)){
            case DAY86:
                if(go){list86=day_choice86;continue;}
                set_day86((day_choice86+d+days86())%days86());
                break;
            case DIFF86:
                if(go){list86=level27;continue;}
                set_level86((level27+d+levels86())%levels86());
                break;
            case PLAY86: if(go)PUSH27(CONTROLS21,0);break;
            case EXTRA86:
                if(level27>=13){why27=L27("Недоступно на сложности POSTAL и выше.","Unavailable on POSTAL difficulty or higher.");continue;}
                if(enhanced212)enhanced212=0;
                else PUSH27(EXTRA_WARN212,0);
                break;
            case HOLIDAY86: no_holidays600^=1;break;
            case CLASSIC86: classic28^=1;break;
            case SKIP86: if(!day_choice86)skip28^=1;break;
            }
        }else if(scr==SAVES22&&!live&&sel==0){
            if(boot_available51(3))campaign27=campaign27==3?0:3;
        }else if(scr==PAUSE21&&go){
            int ids[8],n=pause_actions79f(ids);
            if(sel<0||sel>=n){sel=0;dirty=1;continue;}
            int act=ids[sel];
            if(blocked79f(act))continue;
            if(act==P_RESUME79F)break;
            if(act==P_SAVE79F)PUSH27(WRITE27,0);
            else if(act==P_LOAD79F)PUSH27(SAVES22,0);
            else if(act==P_OPTIONS79F)PUSH27(SETUP21,0);
            else if(act==P_AWARDS79F){awards_select211(&awards,campaign27);PUSH27(AWARDS211,0);}
            else if(act==P_CHEAT79F){
                cheat_page212=0;
                PUSH27((mode_flags212&1)?CHEATS212:CHEAT_WARN212,0);
            }else{
                desktop79f=act==P_DESKTOP79F;
                PUSH27(EXIT21,0);
            }
        }else if(scr==SAVES22&&go){
            int row=sel-!live;
            if(row<0||row>=19+special65)continue;
            int n=number511(row,0),status=slots511[n].status;
            if(status<=0){
                why27=status<0?L27("Не удалось прочитать сохранение.","Could not read the save file."):L27("Пустой слот.","Empty slot.");
                continue;
            }
            if(live&&status!=campaign27+1){
                why27=L27("Откройте другую кампанию из главного меню.","Load other campaigns from the main menu.");continue;
            }
            if(!boot_available51(status-1)||!can_start212(status-1))continue;
            campaign27=status-1;
            enhanced212=save27=0;
            restore27=100+n;
            if(live)pending_load27=restore27;
            break;
        }else if(scr==WRITE27&&go){
            if(sel<0||sel>=19)continue;
            int actual=number511(sel,1);if(actual<0||actual>=19)continue;
            slot=100+actual;
            if(slots511[actual].status!=0)PUSH27(OVERWRITE27,0);
            else{save27=slot;break;}
        }else if(scr==OVERWRITE27&&go){
            if(sel){save27=slot;break;}
            POP27();
        }else if(scr==EXIT21&&go){
            if(live?!sel:sel){
                int to_menu=live&&!desktop79f;
                runtime_console_line(to_menu?"EXIT91 pause -> menu":live?"EXIT91 pause -> system":"EXIT91 main -> system");
                /* Show acceptance before any file or driver wait. */
                begin(NULL,960,544,0xff000000u);
                caption27(480,256,24,880,.5f,0xff4b4bffu,
                    to_menu?L27("Возврат в главное меню...","Returning to main menu..."):
                            L27("Выход из игры...","Exiting game..."),1);
                finish21(1);
                store27();
                return_to_menu27=to_menu?2:0;
                if(!to_menu){
                    extern void p2_audio_closing91(void);
                    extern void cancel_menu_warm91(void);
                    p2_audio_closing91();
                    cancel_menu_warm91();
                }
                return 0;
            }
            POP27();
        }else if(scr==ERASE41&&go){
            if(sel){
                if(awards_reset41()!=1){why27=L27("Не удалось сбросить достижения","Could not reset achievements");sel=0;continue;}
                awards_select211(&awards,awards.campaign);
            }
            POP27();
        }else if(scr==RESET27&&go){
            if(sel){
                for(int i=0;i<fields27;i++){
                    *settings27[i]=default27[i];
                }
                dirty_cfg27=1;mixer27();
            }
            POP27();
        }else if(scr==SETUP21&&go){
            int next=option_action91(sel,live);
            if(next<0)continue;
            if(next==HOLIDAYS79&&!unlocked79()){
                why27=unlock_hint79b();dirty=1;continue;
            }
            if(next==AWARDS211)awards_select211(&awards,campaign27);
            PUSH27(next,0);
        }
        else if(scr==HOLIDAYS79 && sel>=0 && sel<6 && unlocked79()){
            forced79^=1<<sel;dirty_cfg27=1;dirty=1;
        }
        else if(scr==GAME27&&game_item51==5&&go)PUSH27(SIGHT27,0);
        else if(scr==INPUT27&&sel==0&&go)PUSH27(CONTROLS21,0);
        else {
            Slider012 v=slider_for012(scr,sel);
            if(v.value){
                if(scr==SOUND27&&!audio_ok)continue;
                *v.value=(int)clamp(*v.value+v.step*d,v.lo,v.hi);
            }
            else if(scr==GAME27&&sel==0)autosave27^=1;
            else if(scr==GAME27&&sel==1)pick_weapon27^=1;
            else if(scr==GAME27&&sel==2)empty_switch27^=1;
            else if(scr==GAME27&&game_item51==3)pick_item27^=1;
            else if(scr==GAME27&&game_item51==4){toggle27^=1;crouched27=0;}
            else if(scr==GAME27&&game_item51==6)show_timer41^=1;
            else if(scr==GAME27&&game_item51==7){enabled65^=1;dirty_cfg27=1;pad28_reset();}
            else if(scr==INPUT27&&sel==2)invert_y^=1;
            else if(scr==PERF27&&sel==0)show_fps^=1;
            else if(scr==SOUND27&&sel==6){subtitles63^=1;dirty_cfg27=1;}
            else if(scr==SOUND27&&audio_ok){
                if(sel==0)sound_on^=1;
                if(sel==5)reverse27^=1;
            }else if(scr==SIGHT27){
                if(sel==0)sight27^=1;
                if(sel==1){
                    int count=reticles48?reticle_count57:3;
                    style27=1+(style27-1+d+count)%count;
                }
            }else continue;
            dirty_cfg27=1;mixer27();
        }
    }
    #undef PUSH27
    #undef POP27
    for(int i=0;i<45;i++){
        if(sceCtrlPeekBufferPositive(0,&pad,1)<=0||!(pad.buttons&(SCE_CTRL_CROSS|SCE_CTRL_CIRCLE|SCE_CTRL_SELECT|SCE_CTRL_START|SCE_CTRL_SQUARE)))break;
        sceDisplayWaitVblankStart();
    }
    if(first==MAP21){reset_map68();audio_music34(0);}
    if(first==PAPER22||first==MAP21)audio_map_stop27();
    release_guide28();store27();button_state21=pad.buttons;
    if(!live)audio_theme414(-1);
    audio_pause(!live||pending_load27!=0||!sound_on);
    previous=started=sceKernelGetProcessTimeWide();frames=0;
    return 1;
}
static int menu_loop(int first,int live){
    if(!plain418)load_plain418();
    int result=run_menu419(first,live);
    release_menu_font419();
    return result;
}
int scene_frontend(void){
    audio_probe27();
    voiceLanguage85=voice_language85();
    if(!voiceLanguage85)voiceLanguage85=audio_languages27();
    languages27=text_language85();
    if(!languages27)languages27=voiceLanguage85;
    runtime_console_line(languages27==2?"LANG85 English":"LANG85 Russian");
    runtime_console_line(voiceLanguage85==2?"VOICE85 English":"VOICE85 Russian");
    if(!warning_start49)show_warning49();
    load_art48();
    mixer27();
    int start=menu_loop(WARNING21,0);
    extern void p2_boundary75(void);
    p2_boundary75();
    front_free22();stats_free30();
    if(!start){take_models512(-1);return 0;}
    began513=sceKernelGetProcessTimeWide();
    runtime_console_line("START53c menu accepted");
    intro27=!restore27&&!day_choice86&&(campaign27==0||campaign27==2||(campaign27==3&&two_weeks600));
    start_card413(0);
    if(initial_failed75){runtime_console_line("GXM75 loading screen failed, no simulation");return 0;}
    if(!models_init(root500())){runtime_console_line("ERROR: model data");return 0;}
    hud_load22();load_marks27();load_cross27();warm_effects49();
    runtime_console_line("START512 GPU ready");
    return 1;
}

// The immutable collision and clip libraries are shared by all restarts.
void scene_owner46(int campaign){owner212=campaign;}
// Rust calls this after dropping the outgoing VM. Retire the scene and
// reset transient UI before allocating another map in the same process.
void scene_reload46(int slot){
    release_level212();
    day_choice86=0;restore27=slot;
    restore_card511(slot);
    initial_progress48(1);
    save27=pending_load27=mode_cmd212=return_to_menu27=0;
    timer_seconds41=0;
    panel_open=crouched27=0;
    map_day=-1;ref_count=0;hud22.pending=0;
    memset(&game,0,sizeof game);
    intro27=0;
    line21(PORT91("Загрузка игры","Loading game"),0);
}
void scene_reload_error46(int slot){
    scene_progress33(0);
    menu_begin47(1,1,-1,167,840,L27("Загрузить игру","Load Game"));
    menu_notice47(245,840,slot?
        L27("Не удалось загрузить сохранение.","Could not load the saved game."):
        L27("В этой игре пока нет сохранений.","No saved game yet for this playthrough."),1);
    finish21(1);
    for(int i=0;i<120;i++)sceDisplayWaitVblankStart();
    return_to_menu27=2;
}
void scene_finish212(int access){
    if(access>=0)access212=access;
    owner212=campaign27;
    menu_loop(STATS22,1);
    if(access<0){
        menu_begin47(1,1,-1,167,840,L27("Сохранить игру","Save Game"));
        menu_notice47(245,840,L27("Не удалось сохранить прохождение.","Could not save your campaign completion."),1);
        finish21(1);
        for(int i=0;i<120;i++)sceDisplayWaitVblankStart();
    }
    return_to_menu27=2;
}
int scene_return212(void){
    scene_cancel49();
    release_level212();
    mode_cmd212=mode_flags212=enhanced212=0;
    timer_seconds41=0;
    pending_load27=0;
    day_choice86=restore27=save27=skip28=classic28=panel_open=crouched27=0;
    map_day=-1;ref_count=0;hud22.pending=0;memset(&game,0,sizeof game);
    int start=menu_loop(MAIN21,0);
    extern void p2_boundary75(void);
    p2_boundary75();
    front_free22();stats_free30();
    if(start){
        intro27=!restore27&&!day_choice86&&(campaign27==0||campaign27==2||(campaign27==3&&two_weeks600));
        start_card413(0);
    if(initial_failed75){runtime_console_line("GXM75 loading screen failed, no simulation");return 0;}
    }
    return start;
}





