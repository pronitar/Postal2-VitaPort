typedef struct {char label[256],value[384]; int32_t style;} StatRow212;
_Static_assert(sizeof(StatRow212)==644,"stats ABI");
extern int32_t stats_row212(int32_t index,int32_t english,StatRow212 *out);
static int stat_count212,stat_seen212;
static uint64_t stat_begin212;


static vita2d_texture *stat_art30;
static void stats_free30(void){
    if(stat_art30){vita2d_free_texture(stat_art30);stat_art30=NULL;}
}
static void stats_start212(void){
    if(!stat_art30){
        FILE *f=fopen("ux0:data/postal2-vita/stats30.bin","rb");
        if(f){
            char header[8];
            if(fread(header,1,8,f)==8&&!memcmp(header,"P2STAT30",8)){
                stat_art30=vita2d_create_empty_texture(960,544);
                if(stat_art30 && (fread(vita2d_texture_get_datap(stat_art30),4,960*544,f)!=960*544 || fgetc(f)!=EOF))
                    stats_free30();
            }
            fclose(f);
        }
    }
    stat_count212=stats_row212(0,english27,NULL);
    if(stat_count212<0||stat_count212>40)stat_count212=0;
    stat_seen212=-1;stat_begin212=sceKernelGetProcessTimeWide();
}
static int stats_visible212(void){
    uint64_t tenths=(sceKernelGetProcessTimeWide()-stat_begin212)/100000ULL;
    if(tenths>=(unsigned)stat_count212)return stat_count212;
    return (int)tenths+1;
}
static int stats_animating212(void){
    return stat_seen212!=stats_visible212();
}
/* PC StatsScreen: 4:3 image, columns at 20% and 70%, start at 6%, increment 2.5%. */
static void stats_paint212(void){
    begin(NULL,960,544,0xff000000);
    if(stat_art30)vita2d_draw_texture_scale(stat_art30,117,0,726.f/960.f,1.f);
    stat_seen212=stats_visible212();
    const float left=262.f,right=625.f;
    const uint32_t red=0xff0a0ab4;
    StatRow212 r;
    int rows=stat_count212;
    for(int i=stat_count212-1;i>=0&&i>=stat_count212-3;i--){
        if(!stats_row212(i,english27,&r)||r.style<4)break;
        rows--;
    }
    const float dy=fminf(13.6f,485.f/(rows+5.f));
    const float size=fminf(11.5f,dy);
    float y=32.64f;
    for(int i=0;i<stat_seen212;i++){
        if(!stats_row212(i,english27,&r))break;
        uint32_t color=r.style==1?0xff9256cd:r.style==2?0xff00ffff:r.style==3?0xff00ff00:red;
        if(r.style==4){
            char mods[644];
            snprintf(mods,sizeof mods,"%s %s",r.label,r.value);
            caption27(480,floorf(y)-1,size,706,.5f,red,mods,1);
        }else if(r.style==5){
            y+=2*dy;
            caption27(480,roundf(y)-2,24,706,.5f,red,r.label,1);
            caption27(480,roundf(y)+15,28,706,.5f,red,r.value,1);
        }else if(r.style==6){
            caption27(480,roundf(y)+51,15,706,.5f,red,L27("Теперь читы доступны из игрового меню!","Cheats are now available in the game menu!"),1);
        }else{
            caption27(left,floorf(y)-1,size,354,0,color,r.label,1);
            caption27(right,floorf(y)-1,size,213,0,color,r.value,1);
            y+=dy;
        }
    }
    if(!stat_count212)caption27(480,240,23,706,.5f,CREAM,L27("Статистика недоступна","Statistics unavailable"),1);
    finish21(1);
}


