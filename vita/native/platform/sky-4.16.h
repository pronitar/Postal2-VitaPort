// One RGB565 page, reused between maps. All pages come from the user's retail packages.
// Selection IDs follow the output order of skies-4.16.cs.
typedef struct { const char *map; int page,yaw; } SkyMap415;
static int sky_page415=-1,sky_cache415=-1,sky_day415=-1,sky_campaign415=-1;
static char sky_map415[49];
static int sky_apocalypse415;
void scene_sky_apocalypse415(int active){
    if(sky_apocalypse415!=active){
        sky_apocalypse415=active;
        sky_campaign415=-1;
    }
}
static float sky_cos415=1.f,sky_sin415;
static int sky_pick415(const char *map,int day,int pl,int *yaw){
    *yaw=0;
    // PL also opens the unprefixed retail Brewery, Hospital, MilitaryBase4 and police.
    if(pl&&!strncasecmp(map,"pl-",3)){
        map+=3;
        // DayBlocker skins and yaw for Day_A and Day_B through Day_E.
        if(!strcasecmp(map,"rwsblock")){*yaw=day?-40152:39952;return day?24:21;}
        if(!strcasecmp(map,"Industry")){*yaw=day?9000:-12504;return day?23:21;}
        if(!strcasecmp(map,"EastMall")||!strcasecmp(map,"WestMall")||!strcasecmp(map,"Highlands")||!strcasecmp(map,"EndOfMonday")){
            *yaw=day?9000:42000;return day?22:21;
        }
        static const SkyMap415 modes[]={
            {"suburbs-1",15,73728},{"suburbs-2",16,-51200},{"WinterWonderLand",16,-51200},
            {"suburbs-3",17,-50176},{"Hell_ent",17,-50176},{"suburbs-4",18,15360},{"BanditHideout",18,24576},
            {"Greenbelt1",19,-46464},{"Greenbelt2",20,19456},{"EndOfThursday",20,19456},{"Industry2",20,19456},
            {"Junkyard",20,19072},{"Brewery",21,42000},{"Church",22,3880},{"Saloon",21,3880},
            {"Estates",25,16000},{"forest",26,-46464},{"JunkyardArena",27,0},{"JunkyardArena-Apoc",27,0},
            {"Meadow",27,0},{"Outro",28,131000},{"Compound",3,3072},{"FinalBoss",29,0}
        };
        for(unsigned i=0;i<sizeof modes/sizeof *modes;i++)if(!strcasecmp(map,modes[i].map)){
            *yaw=modes[i].yaw;return modes[i].page;
        }
        return -1; // Interior/cinematic without a textured sky dome.
    }
    static const SkyMap415 fixed[]={
        {"intro",3,0},{"HomeAtNight",3,0},{"DogPound",5,0},{"Gayfish2",5,0},{"LowerParadise3",5,0},
        {"MilitaryBase",6,0},{"MilitaryBase2",7,0},{"MilitaryBase4",7,0},{"MilitaryBase3",8,0},
        {"Hospital",9,0},{"TrainingCamp-part1",10,0},{"TrainingCamp-part2",10,0},{"TrainingCamp-part3",10,0},
        {"TrainingCamp2",11,0},{"TrainingCamp4",11,0},{"Bridge",12,0},{"LowerParadise2",13,0},{"Gayfish",14,0},
        {"ElephantPreserve",1,3072},{"VincesHouse",1,3072},{"TrainingCamp3",-1,0},{"slaughterhouse",-1,0},{"Napalm",-1,0}
    };
    for(unsigned i=0;i<sizeof fixed/sizeof *fixed;i++)if(!strcasecmp(map,fixed[i].map)){
        *yaw=fixed[i].yaw;return fixed[i].page;
    }
    // Six MaterialSwitch positions in Zo_Skies, two share the same dusk layers.
    static const int days[]={0,1,2,3,3,4};
    *yaw=3072;
    // AWPGameInfo.ChangeSkyByDay maps the weekend to switch 1.
    // P2GameInfoSingle and AWP both advance the switch at the apocalypse.
    if(campaign27==2&&day>=5)day=1;
    if(sky_apocalypse415&&day<5)day++;
    return days[day<0?0:day>5?5:day];
}
extern Stream53c *ui500_open_sky0112(const char *root,const char *map,int day,int campaign,int apoc,int *yaw);
static void sky_prepare415(void){
    if(sky_campaign415==campaign27&&sky_day415==(int)game.day&&!strcmp(sky_map415,map_name))return;
    sky_campaign415=campaign27;sky_day415=(int)game.day;
    snprintf(sky_map415,sizeof sky_map415,"%.48s",map_name);
    int yaw=0,id=sky_pick415(map_name,sky_day415,campaign27==3,&yaw);
    if(!sky_present57)id=-1;
    if(sky_rotation57)yaw=sky_rotation57;
    sky_page415=-1;
    if(!sky_present57)return;
    Stream53c *f=ui500_open_sky0112(root500(),map_name,sky_day415,campaign27,sky_apocalypse415,&yaw);
    float angle=yaw*.00009587379924f;
    sky_cos415=cosf(angle);sky_sin415=sinf(angle);
    if(!f && id<0)return;
    if(!f && id==sky_cache415&&sky48){sky_page415=id;return;}
    if(!f && id>4)return;
    const int position=id==4?5:(id==3&&sky_day415==4?4:id);
    const int authored=f!=NULL;
    if(!f)f=ui500_open(root500(),14,position);
    if(!f)return;
    {
        // Never modify texture memory referenced by the previous scene.
        vita2d_wait_rendering_done();
        if(!sky48){
            sky48=vita2d_create_empty_texture_format(256,256,SCE_GXM_TEXTURE_FORMAT_R5G6B5);
            if(sky48)vita2d_texture_set_filters(sky48,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        }
        sky_cache415=-2;
        if(sky48&&ui500_read(vita2d_texture_get_datap(sky48),1,131072,f)==131072)
            sky_page415=sky_cache415=authored?30:id;
    }
    ui500_close(f);
}
static void draw_sky48(Vec3 front,Vec3 right,Vec3 up,float zoom){
    if(!sky48)return;
    if(sky_page415<0)return;
    const int legacy=0;
    enum { cols=16, rows=10, count=cols*rows*6 };
    if(vita2d_pool_free_space()<count*sizeof(vita2d_texture_vertex)+196640u)return;
    vita2d_texture_vertex *mesh=vita2d_pool_memalign(count*sizeof(*mesh),16);
    if(!mesh)return;
    vita2d_texture_vertex line[2][cols+1];
    // The retail haze cylinder is centred above the sky camera. Match its
    // lower band separately for the cinematic and the daytime street.
    float lift=legacy?(!strcasecmp(map_name,"intro")?.21f:.125f):0.f;
    unsigned n=0;
    for(int j=0;j<=rows;j++){
        vita2d_texture_vertex *curr=line[j&1],*last=line[1-(j&1)];
        for(int i=0;i<=cols;i++){
            float x=960.f*i/cols,y=544.f*j/rows;
            float a=(x-480)/(480*zoom),b=(272-y)/(480*zoom);
            float dx=front.x+right.x*a+up.x*b;
            float dy=front.y+right.y*a+up.y*b;
            float dz=front.z+right.z*a+up.z*b;
            float radius=sqrtf(1.f+a*a+b*b);
            dz-=lift*radius;
            radius=sqrtf(dx*dx+dy*dy+dz*dz);
            float scale=legacy?(125.f/256.f)/(radius+fmaxf(dz,0.f)):(100.f/256.f)/fmaxf(.001f,radius+dz);
            if(!legacy){
                float x0=dx;
                dx=x0*sky_cos415+dy*sky_sin415;
                dy=dy*sky_cos415-x0*sky_sin415;
                if(dz<0)scale=fminf(scale,(125.f/256.f)/fmaxf(.001f,sqrtf(dx*dx+dy*dy)));
            }
            float u=.5f+dx*scale,v=.5f+dy*scale;
            if(legacy&&dz<0.f){
                // Below the horizon the rim is uniform, including directly down.
                u=.5f;v=.998f;
                float len=sqrtf(dx*dx+dy*dy);
                if(len>.001f){u=.5f+dx*.498f/len;v=.5f+dy*.498f/len;}
            }
            curr[i]=(vita2d_texture_vertex){x,y,.5f,u,v};
            if(j&&i){
                mesh[n++]=last[i-1];mesh[n++]=last[i];mesh[n++]=curr[i-1];
                mesh[n++]=curr[i-1];mesh[n++]=last[i];mesh[n++]=curr[i];
            }
        }
    }
    sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_DISABLED);
    vita2d_draw_array_textured(sky48,SCE_GXM_PRIMITIVE_TRIANGLES,mesh,count,0xffffffff);
    sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_ENABLED);
}
