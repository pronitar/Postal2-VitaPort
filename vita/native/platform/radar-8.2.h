/* Local P2Misc / nathans atlas, independent of the level renderer. */
typedef struct {float x,y;uint32_t flags;} RadarDot30;
typedef struct {
    int32_t state,target,kills,count;
    float x,y,seconds,anim;
    RadarDot30 dots[48];
} RadarFrame30;
_Static_assert(sizeof(RadarFrame30)==608,"radar ABI");
extern int32_t radar_read30(RadarFrame30 *);
static vita2d_texture *scope68[8],*ballot68[5];
static int radar_tried30,radar_last30,vote_try68,vote68;
static uint64_t radar_time30;
void scene_vote68(int count){vote68=count;}
static void radar_free30(void){
    for(int i=0;i<8;i++){if(scope68[i])vita2d_free_texture(scope68[i]);scope68[i]=NULL;}
    for(int i=0;i<5;i++){if(ballot68[i])vita2d_free_texture(ballot68[i]);ballot68[i]=NULL;}
    radar_tried30=radar_last30=vote_try68=vote68=0;
}
static void prepare68(void){
    RadarFrame30 f;
    Image65 jobs[13]={0};unsigned count=0;
    if(!radar_tried30&&radar_read30(&f)){
        const char *names[]={"P2Misc.Fish_Radar.Bass_Sniffer","P2Misc.Fish_Radar.Bass_Sniffer_Lens",
        "P2Misc.Fish_Radar.Fish","P2Misc.Fish_Radar.boat","nathans.RadarPlugIns.cophat","nathans.RadarPlugIns.fishgun",
        "nathans.Chompy.Chompy1","nathans.Chompy.Chompy2"};
        for(unsigned i=0;i<8;i++){
            int w=i<2?256:i>=6?32:16;
            scope68[i]=job65(&jobs[count++],names[i],w,i==3?32:w);
        }
        radar_tried30=1;
    }
    if(vote68&&!vote_try68){
        const char *names[]={"JakeWS.Misc.WSBallotTrans","JakeWS.Misc.WSBallotTile",
        "p2misc.vote.hole_punched","p2misc.vote.hole_hanging","p2misc.vote.hole_dimpled"};
        for(int i=0;i<5;i++){
            int n=i==0?512:i==1?128:32;
            ballot68[i]=job65(&jobs[count++],names[i],n,n);
        }
        vote_try68=1;
    }
    if(count){
        int n=retail_art65(root500(),jobs,count);
        char line[96];snprintf(line,sizeof line,"PANELS68 radar=%d ballot=%d textures=%d/%u",radar_tried30,vote_try68,n,count);
        runtime_console_line(line);
    }
}
static void draw_ballot68(void){
    if(vote68<=0)return;
    solid(0,0,960,544,0xff000000);
    if(ballot68[1])for(int x=0;x<960;x+=128)for(int y=0;y<544;y+=128)vita2d_draw_texture(ballot68[1],x,y);
    if(ballot68[0])vita2d_draw_texture_scale(ballot68[0],117,0,726.f/512,544.f/512);
    const int ys[]={292,554,756};
    for(int i=0;i<3 && i+1<vote68;i++)if(ballot68[i+2])
        vita2d_draw_texture_scale(ballot68[i+2],117+481*726.f/1024,ys[i]*544.f/1024,726.f/1024,544.f/1024);
}
static void radar_icon30(float x,float y,int u,int v,int w,int h,float scale,uint32_t color){
    int i=v==0?(u!=0):u==0?2:u==24?3:u==48?4:u==72?5:u==96?6:7;
    if(scope68[i])vita2d_draw_texture_tint_part_scale(scope68[i],x-w*scale*.5f,y-h*scale*.5f,0,0,w,h,scale,scale,color);
}
static void radar_draw30(void){
    RadarFrame30 f;
    if(!radar_read30(&f)){radar_last30=0;return;}
    if(!scope68[0])return;
    uint64_t t=sceKernelGetProcessTimeWide();
    if(f.state!=radar_last30){radar_time30=t;radar_last30=f.state;}
    float fraction=fminf(1.f,(t-radar_time30)/320000.f);
    float slide=f.state==1?1.f-fraction:f.state==5?fraction:0.f;
    float x=854.f,y=415.f+slide*200.f;
    radar_icon30(x,y+20,0,0,256,256,.75f,0xffffffff);
    if(f.state==1||f.state==5)return;
    unsigned alpha=f.state==3?155:((t/66000)%2?125:35);
    radar_icon30(x,y,256,0,256,256,.75f,(alpha<<24)|0x00ffffff);
    if(f.state!=3)return;
    radar_icon30(x,y,24,264,16,32,.59f,0xffffffff);
    for(int i=0;i<f.count&&i<48;i++){
        RadarDot30 d=f.dots[i];
        float a=x+53*d.x,b=y+49*d.y;
        radar_icon30(a,b,0,264,16,16,1.f,0xffffffff);
        if(d.flags&1)radar_icon30(a,b-7,48,264,16,16,.91f,0xffffffff);
        if(d.flags&2)radar_icon30(a+6,b+4,72,264,16,16,.92f,0xffffffff);
    }
    if(f.target>0){
        if(f.target<=3){
            float a=x+53*f.x,b=y+49*f.y;
            int u=f.anim>.1f?136:96;
            radar_icon30(a+1,b+1,u,264,32,32,.77f,0xe0120e0b);
            radar_icon30(a,b,u,264,32,32,.77f,0xff58eaff);
        }
        char text[100];
        if(f.target>=9)snprintf(text,sizeof text,L27("Результат: %d","Score: %d"),(int)f.kills);
        else snprintf(text,sizeof text,"Chompy   %.1f   /   %d",(double)fmaxf(0,f.seconds),(int)f.kills);
        caption27(x,321,16,188,.5f,HOT,text,1);
        if(f.target==1||f.target==10)
            caption27(200,rows85(26),19,495,0,CREAM,f.target==1?L27("Левый стик  начать","Left stick to start"):L27("Левый стик  продолжить","Left stick to continue"),1);
    }
}

