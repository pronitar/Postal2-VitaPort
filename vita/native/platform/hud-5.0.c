/* Read textures from original game packages. */
typedef struct { char key[48]; uint16_t u,v,w,h,ow,oh; } Sprite22;
_Static_assert(sizeof(Sprite22)==60,"P2HUD260 index");
typedef struct {float x,y,cx,cy;char loc[48],label[48],cross[48];} ErrandMark22;
static struct {
    Sprite22 sprites[296];
    char papers[6][48],item[48];
    Vec3 pos[7];
    ErrandMark22 marks[12];
    unsigned count;

    int amount,pending,stats[4],paper_day;
    vita2d_texture *sheet,*paper;
} hud22;

// Both images come from the same local game as the map and HUD atlas.
static vita2d_texture *zipper34,*strip34;
static int pad34_map_selected(void){
    return !strcasecmp(hud22.item,"MapInv")||!strcasecmp(hud22.item,"PLMapInv")||!strcasecmp(hud22.item,"Map");
}
static void art_load34(void){
    if(zipper34&&strip34)return;
    Stream53c *native=ui500_open(root500(),13,0);
    char magic[8];
    int ok=native && ui500_read(magic,1,8,native)==8 && !memcmp(magic,"P2UI3400",8);
    if(ok){
        zipper34=vita2d_create_empty_texture(128,256);
        strip34=vita2d_create_empty_texture(512,11);
        ok=zipper34 && strip34 && ui500_read(vita2d_texture_get_datap(zipper34),1,131072,native)==131072 &&
            ui500_read(vita2d_texture_get_datap(strip34),1,22528,native)==22528;
    }
    if(native)ui500_close(native);
    if(!ok){
        if(zipper34)vita2d_free_texture(zipper34);
        if(strip34)vita2d_free_texture(strip34);
        zipper34=strip34=NULL;
        runtime_console_line("Missing zipper or progress material or texture allocation failed");
        return;
    }
    vita2d_texture_set_filters(zipper34,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    vita2d_texture_set_filters(strip34,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
}

typedef struct {
    int32_t armor;float wanted,clock;int32_t hint;
    char vest[48],item[48],weapon[48],ammo[32],class_name[48],pickup[48],message[256],first[256],second[256];float offset;char amount[32];
    float heart_x,heart_y;int32_t heart_catnip;
} Status42;
_Static_assert(sizeof(Status42)==1104,"HUD ABI");
static Status42 state42;
static float scene_clock016(void){return state42.clock;}
static struct {char key[48],text[256];} localized42[512];
static unsigned translations42,base42;
static vita2d_texture *extra42;
static char pickup42[256];
static float expire42;
// UE2 TriggeredHint calls P2Player.SendHintText. Keep its separate lifetime
// so a simultaneous pickup cannot erase the transition reminder.
static float transition_until45;
/* Keep the installed localization intact. Substitute the binding, never the action. */
static char transition45[1536];
static void bindings61(char *dst,size_t cap,const char *s){
    const struct {const char *from,*to;} keys[]={
        {"Нажми %KEY_UseZipper%","Коснись нижнего правого угла экрана"},
        {"нажми %KEY_UseZipper%","коснись нижнего правого угла экрана"},
        {"Нажми %KEY_ToggleToHands%","Коснись значка оружия"},
        {"нажми %KEY_ToggleToHands%","коснись значка оружия"},
        {"нажимать %KEY_ToggleToHands%","касаться значка оружия"},
        {"Press %KEY_ToggleToHands%","Tap the weapon icon"},
        {"Press %KEY_UseZipper%","Tap the lower right corner"},
        {"%KEY_Fire%","R"},{"%KEY_AltFire%","L"},{"%KEY_QuickUseMap%","SELECT"},
        {"%KEY_Jump%","X"},{"%KEY_WantsToSkip%","X"},
        {"%KEY_GameOverRestart%","X"},
        {"%KEY_UseZipper%",L27("нижний правый угол экрана","lower right corner")},
        {"%KEY_ToggleToHands%",L27("значок оружия","weapon icon")},
        /* The same key token is used in the map and its Russian .int. */
        {"%KEY_InventoryActivate%",L27("треугольник","Triangle")},
        {"%KEY_ThrowWeapon%",L27("вниз на крестовине","D-pad Down")},
        {"%KEY_ThrowPowerup%",L27("вверх на крестовине","D-pad Up")},
        {"%KEY_InventoryPrevious%",L27("влево на крестовине","D-pad Left")},
        {"%KEY_InventoryNext%",L27("вправо на крестовине","D-pad Right")},
        {"%KEY_SPECIAL_MOVEMENT%",L27("левый стик","left stick")},
        {"%KEY_SPECIAL_LOOK%",L27("правый стик","right stick")},
        {"%KEY_PrevWeapon%",L27("предыдущее оружие","previous weapon")},
        {"%KEY_NextWeapon%",L27("следующее оружие","next weapon")}
    };
    if(!cap)return;
    size_t n=0;
    while(*s){
        const char *part=s;
        size_t used=1,len;
        while(((unsigned char)s[used]&0xc0)==0x80)++used;
        len=used;
        if(*s=='%'||*s=='P'||(unsigned char)*s>=0xc0){
            for(unsigned i=0;i<sizeof keys/sizeof *keys;i++){
                if(*s!=*keys[i].from)continue;
                size_t k=strlen(keys[i].from);
                if(strncmp(s,keys[i].from,k))continue;
                used=k;part=keys[i].to;len=strlen(part);break;
            }
        }
        if(n+len>=cap)break;
        memcpy(dst+n,part,len);n+=len;s+=used;
    }
    dst[n]=0;
}
static int bottom85;
static int rows85(int height){
    bottom85-=height;
    return bottom85;
}
static const char *wrap61(const char *p){
    const char *start=p,*space=NULL;
    float width=0.f;
    while(*p&&*p!='\n'){
        const char *prev=p;
        if(*p==' ')space=p;
        width+=(fancy27?widths27:advances)[glyph(&p)];
        if(width*20.f>812.f*23.f&&prev>start)return space&&space>start?space:prev;
    }
    return p;
}
static char mode63[96];
typedef struct {
    char text[400],speaker[120];
    float until,pos,alpha;unsigned namecolor,color;int border,del,active,priority;
} Sub65;
static Sub65 subline63[12];
static unsigned nsub63;
static float subtitle_clock96;
static unsigned subtitle_visible96;
static vita2d_texture *subbox65,*corner65,*cell65,*invbox65;
static void load_plain65(void){
    if(plain65)return;
    Stream53c *atlas=ui500_open(root500(),15,19);
    if(!atlas)return;
    int ok=ui500_read(widths65,1,192,atlas)==192&&ui500_read(font_bits,1,sizeof font_bits,atlas)==sizeof font_bits;
    ui500_close(atlas);
    if(!ok)return;
    for(int i=0;i<161;i++)if(!widths65[i]){
        widths65[i]=advances[i];
        const uint32_t *p=vita2d_texture_get_datap(font21);
        if(!p)return;
        for(int y=0;y<32;y++)for(int x=0;x<32;x++){
            unsigned j=((i/16)*32+y)*512+(i%16)*32+x;
            font_bits[j]=p[j]>>24;
        }
    }
    plain65=vita2d_create_empty_texture(512,384);
    if(plain65){
        uint32_t *out=vita2d_texture_get_datap(plain65);
        for(unsigned j=0;j<sizeof font_bits;j++)out[j]=0xffffffu|(font_bits[j]*0x1000000u);
        vita2d_texture_set_filters(plain65,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        runtime_console_line("UI65 P2Fonts.Plain19");
    }
}
static vita2d_texture *gary85;
static void extra_art65(int wants){
    static int loaded85;
    if(!loaded85 && (wants || !strcasecmp(hud22.item,"LeprechaunGaryInv"))){
        loaded85=1;
        Image65 source={0};
        gary85=job65(&source,"Postal2Holidays.leprechaun_icon",64,64);
        if(gary85 && retail_art65(root500(),&source,1)!=1){
            vita2d_free_texture(gary85);gary85=NULL;
        }
    }
    static unsigned attempted;
    unsigned load=(subtitles63?1:0)|(wants?2:0);load&=~attempted;
    if(!load)return;
    Image65 jobs[4]={0};unsigned count=0;
    if(load&1){
        load_plain65();
        subbox65=job65(&jobs[count++],"Postal2Game.TSubBox",32,32);
        corner65=job65(&jobs[count++],"Postal2Game.TSubBoxCorner",32,32);
    }
    if(load&2){
        cell65=job65(&jobs[count++],"xPatchTex.HUD.selector_red",128,64);
        invbox65=job65(&jobs[count++],"nathans.Inventory.blackbox64",64,64);
    }
    attempted|=load;
    retail_art65(root500(),jobs,count);
}
static const char *localized_text42(const char *,const char *);
void scene_mode63(const char *text,const char *key){
    if(*text)text=localized_text42(key,text);
    snprintf(mode63,sizeof mode63,"%s",text);
}
static void remove65(unsigned i){
    if(i>=nsub63)return;
    --nsub63;memmove(subline63+i,subline63+i+1,(nsub63-i)*sizeof(Sub65));
}
void scene_subtitle_frame96(float clock,unsigned visible){
    if(clock<subtitle_clock96)nsub63=0;
    subtitle_clock96=clock;
    subtitle_visible96=visible;
}
void scene_sub63(const char *name,const char *text,float life,int priority,unsigned nc,unsigned tc){
    if(!subtitles63||!text||!*text)return;
    unsigned len=0;for(const char *q=text;*q;len++)glyph(&q);
    if((priority>0&&len<10&&nsub63>=10)||(priority>1&&len<10&&nsub63>5)||(priority>2&&nsub63>5))return;
    char line[1152];snprintf(line,sizeof line,"%s%s%s",name,*name?": ":"",text);
    if(priority>0){
        unsigned queued=0;
        for(unsigned i=0;i<nsub63;i++){
            const Sub65 *v=&subline63[i];
            if(v->del)continue;
            queued++;
            if(!strcmp(v->text,line))return;
        }
        if(priority>=2 && queued>=4)return;
    }
    const char *p=line;unsigned row=0;
    while(*p&&row<10){
        while(*p==' '||*p=='\r'||*p=='\n')p++;
        if(!*p)break;
        const char *q=p,*space=NULL;
        int n=0,w=0;
        while(*q&&*q!='\r'&&*q!='\n'&&n<75){
            const char *before=q;if(*q==' ')space=q;
            w+=(plain65?widths65:advances)[glyph(&q)];
            if(w*23>760*23&&n>0){q=before;break;}
            n++;
        }
        if(*q&&*q!=' '&&*q!='\n'&&*q!='\r'&&space&&space>p)q=space;
        if(q<=p||q-p>=400)break;
        if(nsub63>=5){
            unsigned victim=nsub63;
            for(unsigned i=0;i<nsub63;i++){
                if(subline63[i].del){victim=i;break;}
                if(subline63[i].priority>0 && victim==nsub63)victim=i;
            }
            if(victim<nsub63)remove65(victim);
            else if(priority>0)break;
        }
        if(nsub63==12)remove65(0);
        int extra=0;
        if(priority<2)for(unsigned i=0;i<nsub63;i++)extra+=!subline63[i].del;
        Sub65 *v=&subline63[nsub63++];memset(v,0,sizeof *v);
        memcpy(v->text,p,q-p);
        if(!row&&*name)snprintf(v->speaker,sizeof v->speaker,"%s: ",name);
        v->until=subtitle_clock96+(isfinite(life)&&life>0?life:2.f)+extra;
        v->priority=priority;v->namecolor=nc;v->color=tc;v->alpha=1.f;
        if(nsub63>10)for(unsigned i=0;i<nsub63;i++)if(!subline63[i].del){subline63[i].del=1;break;}
        row++;p=q;
    }
    if(row)subline63[nsub63-1].border=1;
}
static void draw_dialog63(void){
    if(mode63[0]&&!fx30.hide)caption27(19.f,rows85(26),19,820,0,0xff1212ba,mode63,1);
    static float clock,boxalpha,box,start,target,elapsed;
    if(!subtitles63)nsub63=0;
    if(!subtitles63||clock>subtitle_clock96){box=target=boxalpha=0;}
    float dt=clamp(subtitle_clock96-clock,0.f,.1f);clock=subtitle_clock96;
    if(!subtitles63)return;
    boxalpha=clamp(boxalpha+(nsub63?300:-300)*dt,0.f,100.f);
    if(boxalpha<1.f&&!nsub63){box=target=0;return;}
    if(!box)box=33;
    float height=10,stack=0;
    for(unsigned i=0;i<nsub63;){
        Sub65 *v=&subline63[i];
        if(subtitle_clock96>v->until)v->del=1;
        if(box>=height)v->active=1;
        float h=23+((v->border&&i+1<nsub63)?10:0);
        if(v->del){
            if(v->alpha>1)v->alpha=fmaxf(1,v->alpha-dt*500);
            else v->pos=fmaxf(0,v->pos-dt*200);
            if(!v->pos&&v->alpha<=1){remove65(i);continue;}
        }else if(v->active){
            v->pos=fminf(h,v->pos+dt*200);
            v->alpha=fminf(255,v->alpha+dt*500);
        }
        stack+=v->pos;height+=h;i++;
    }
    if(target!=height&&nsub63){target=height;start=box;elapsed=0;}
    elapsed=fminf(.5f,elapsed+dt);
    float t=elapsed*2;
    box=start+(target-start)*t*t*(3-2*t);
    if(!subtitle_visible96)return;
    float y=544-150-box;
    unsigned color=((unsigned)boxalpha<<24)|0xffffffu;
    if(subbox65){
        vita2d_draw_texture_tint_scale(subbox65,80,y,800.f/32.f,box/32.f,color);
        vita2d_draw_texture_tint_scale(subbox65,96,y-16,768.f/32.f,.5f,color);
        vita2d_draw_texture_tint_scale(subbox65,96,y+box,768.f/32.f,.5f,color);
        if(corner65)for(int i=0;i<4;i++){
            vita2d_texture_vertex *v=vita2d_pool_free_space()>256?vita2d_pool_memalign(6*sizeof(*v),16):NULL;
            if(!v)break;
            const int order[]={0,1,2,2,1,3};
            for(int j=0;j<6;j++){
                int k=order[j],sx=k&1,sy=k>>1;
                v[j]=(vita2d_texture_vertex){((i&1)?864.f:80.f)+16*sx,((i&2)?y+box:y-16)+16*sy,.5f,(sx^(i&1))*.5f,(sy^(i>>1))*.5f};
            }
            vita2d_draw_array_textured(corner65,SCE_GXM_PRIMITIVE_TRIANGLES,v,6,color);
        }
    }
    y=544-150-stack-5;
    for(unsigned i=0;i<nsub63;i++){
        Sub65 *v=&subline63[i];unsigned a=((unsigned)v->alpha)<<24;
        if(v->active){
            drawtext27(plain65?plain65:font21,plain65?widths65:advances,100,y-1,23,a|v->color,v->text);
            if(v->speaker[0])drawtext27(plain65?plain65:font21,plain65?widths65:advances,100,y-1,23,a|v->namecolor,v->speaker);
        }
        y+=v->pos;
    }
}

static void draw_transition45(void){
    if(!transition45[0]||state42.clock>=transition_until45)return;
    char line[sizeof transition45];
    const char *p=transition45,*lines[20];unsigned count=0;
    while(*p&&count<20){
        lines[count++]=p;p=wrap61(p);
        while(*p==' '||*p=='\n')p++;
    }
    float y=rows85(26*(int)count);
    for(unsigned i=0;i<count;i++,y+=26.f){
        const char *start=lines[i];size_t n=wrap61(start)-start;
        memcpy(line,start,n);line[n]=0;
        ui_text(18.4f,y+1.f,20.f,0xff191919,line);
        ui_text(17.4f,y,20.f,0xff0a0ab4,line);
    }
}




void scene_hint45(const char *msg,float life){
    if(!msg || !*msg || !isfinite(life) || life<=0.f)return;
    const char *text=msg;
    if(!english27 && strstr(msg,"yellow sign") && strstr(msg,"level transition")){
        if(strstr(msg,"hourglass"))
            text="Видишь этот желтый знак? Нет, не RWS, идиот, а знак с песочными часами. Он означает переход между уровнями.";
        else if(strstr(msg,"to your right"))
            text="Желтый знак справа от тебя означает переход между уровнями...";
        else if(strstr(msg,"See those"))
            text="Видишь эти желтые знаки? Они означают переход между уровнями.";
        else text="Желтые знаки означают переход между уровнями...";
    }
    bindings61(transition45,sizeof transition45,text);
    transition_until45=state42.clock+life;
}
static void load_extra42(void){
    if(extra42||!hud22.sheet)return;
    Stream53c *f=ui500_open(root500(),17,0);
    uint32_t h[4];
    base42=hud22.count;
    int ok=f&&ui500_read(h,4,4,f)==4&&!memcmp(h,"P2HUD420",8)&&h[2]<=128&&h[3]<=512&&
        ui500_read(hud22.sprites+base42,60,h[2],f)==h[2]&&ui500_read(localized42,304,h[3],f)==h[3];
    if(ok){
        for(unsigned i=0;i<h[2];i++){
            Sprite22 *r=hud22.sprites+base42+i;
            if(r->key[47]||!r->w||!r->h||r->u+r->w>1024||r->v+r->h>512||!r->ow||!r->oh||r->ow>2048||r->oh>2048)ok=0;
        }
        for(unsigned i=0;i<h[3];i++)if(localized42[i].key[47]||localized42[i].text[255])ok=0;
    }
    if(ok){
        extra42=vita2d_create_empty_texture(1024,512);
        ok=extra42&&ui500_read(vita2d_texture_get_datap(extra42),1,2097152,f)==2097152;
    }
    if(f)ui500_close(f);
    if(ok){
        vita2d_texture_set_filters(extra42,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        hud22.count=base42+h[2];translations42=h[3];
    }else{
        if(extra42)vita2d_free_texture(extra42);
        extra42=NULL;runtime_console_line("HUD57 extra resources unavailable");
    }
}
static vita2d_texture *weapons415;
static unsigned base415;
static void load_weapons415(void){
    if(boot_version51()==1000)return; /* Stock weapon icons are in HUDPack. No WMD patch. */
    if(weapons415||!hud22.sheet||hud22.count>288)return;
    void *f=ui500_open(root500(),3,0);
    uint32_t h[4];
    base415=hud22.count;
    int ok=f&&ui500_read(h,4,4,f)==4&&!memcmp(h,"P2HUD415",8)&&h[2]>0&&h[2]<=8&&h[3]==320*128&&
           ui500_read(hud22.sprites+base415,60,h[2],f)==h[2];
    if(ok)for(unsigned i=0;i<h[2];i++){
        Sprite22 *r=hud22.sprites+base415+i;
        if(!r->key[0]||r->key[47]||!r->w||!r->h||r->u+r->w>320||r->v+r->h>128||
           !r->ow||!r->oh||r->ow>2048||r->oh>2048)ok=0;
    }
    if(ok){
        weapons415=vita2d_create_empty_texture(320,128);
        ok=weapons415&&ui500_read(vita2d_texture_get_datap(weapons415),4,320*128,f)==320*128;
    }
    if(f)ui500_close(f);
    if(ok){
        vita2d_texture_set_filters(weapons415,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        hud22.count+=h[2];
    }else{
        if(weapons415)vita2d_free_texture(weapons415);
        weapons415=NULL;runtime_console_line("Weapon texture load failed");
    }
}
static vita2d_texture *sheet42(const Sprite22 *s){
    if(weapons415&&s>=hud22.sprites+base415)return weapons415;
    return extra42&&s>=hud22.sprites+base42?extra42:hud22.sheet;
}
static const char *localized_text42(const char *key,const char *fallback){
    if(!english27)for(unsigned i=0;i<translations42;i++)if(!strcasecmp(localized42[i].key,key))return localized42[i].text;
    return fallback;
}
void scene_status42(const Status42 *s){
    if(s->clock<state42.clock){expire42=0;transition_until45=0;nsub63=0;}
    state42=*s;
    if(s->pickup[0]){
        snprintf(pickup42,sizeof pickup42,"%s",!strcmp(s->pickup,"PickupMessagePlus")?s->message:localized_text42(s->pickup,s->message));
        expire42=s->clock+3.f;
    }
}
static void hud_load22(void){
    if(hud22.sheet)return;
    art_load34();
    void *f=ui500_open(root500(),0,0);
    if(!f){runtime_console_line("Original HUD unavailable");return;}
    uint32_t h[4];
    int ok=ui500_read(h,4,4,f)==4&&!memcmp(h,"P2HUD260",8)&&h[2]<=160&&h[2]>=97&&h[3]==6&&
        ui500_read(hud22.pos,12,7,f)==7&&ui500_read(hud22.sprites,60,h[2],f)==h[2]&&ui500_read(hud22.papers,48,6,f)==6;
    if(ok){
        for(unsigned i=0;i<h[2];i++){
            Sprite22 *r=hud22.sprites+i;
            if(r->key[47]||!r->w||!r->h||r->u+r->w>1024||r->v+r->h>1024||!r->ow||!r->oh||r->ow>1024||r->oh>1024)ok=0;
        }
        for(unsigned i=0;i<6;i++)if(hud22.papers[i][47])ok=0;
        for(unsigned i=0;i<7;i++){
            Vec3 p=hud22.pos[i];
            if(!(p.x>=0&&p.x<=1024&&p.y>=0&&p.y<=1024))ok=0;
        }
    }
    if(ok){
        hud22.sheet=vita2d_create_empty_texture(1024,1024);
        ok=hud22.sheet&&ui500_read(vita2d_texture_get_datap(hud22.sheet),1,4194304,f)==4194304;
    }
    if(ok){
        vita2d_texture_set_filters(hud22.sheet,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        hud22.count=h[2];hud22.paper_day=-1;
        ui500_close(f);f=NULL;load_extra42();load_weapons415();runtime_console_line("HUD and errand atlas ready");
    }else{
        if(hud22.sheet)vita2d_free_texture(hud22.sheet);
        hud22.sheet=NULL;runtime_console_line("HUD atlas or memory error");
    }
    ui500_close(f);
}
static int read_paper22(int day){
    if(day<0||day>4||!hud22.count)return 0;
    if(hud22.paper&&hud22.paper_day==day)return 1;
    char name[32];snprintf(name,sizeof name,"newspaper_day_%d",day+1);
    int i=0;while(i<6&&strcmp(hud22.papers[i],name))i++;
    if(i==6)return 0;
    void *f=ui500_open(root500(),4,day);if(!f)return 0;
    if(!hud22.paper){
        hud22.paper=vita2d_create_empty_texture(512,512);
        if(hud22.paper)vita2d_texture_set_filters(hud22.paper,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    }
    int ok=hud22.paper&&
        ui500_read(vita2d_texture_get_datap(hud22.paper),1,1048576,f)==1048576;
    ui500_close(f);hud22.paper_day=ok?day:-1;
    return ok;
}
void scene_inventory(const char *class_name,int amount,int screen){
    snprintf(hud22.item,sizeof hud22.item,"%.47s",class_name?class_name:"");
    hud22.amount=amount;if(screen>0&&screen<=3)hud22.pending=screen;
}
void scene_stats22(int killed,int spent,int doors,int arrested){
    hud22.stats[0]=killed;hud22.stats[1]=spent;hud22.stats[2]=doors;hud22.stats[3]=arrested;
}
extern void scene_notice(const char *);
static const char *leaf22(const char *name){
    if(!name)return "";
    const char *p=strrchr(name,'.');return p?p+1:name;
}
void scene_errand22(unsigned index,const char *texture,float x,float y,const char *label){
    if(index>=12)return;
    ErrandMark22 *m=hud22.marks+index;
    m->x=x;m->y=y;
    snprintf(m->loc,sizeof m->loc,"%.47s",leaf22(texture));
    snprintf(m->label,sizeof m->label,"%.47s",leaf22(label));
}
void scene_cross27(unsigned index,const char *key,float x,float y){
    if(index>=12)return;
    ErrandMark22 *m=hud22.marks+index;
    m->cx=x;m->cy=y;
    snprintf(m->cross,sizeof m->cross,"%.47s",leaf22(key));
}
static Sprite22 *sprite22(const char *name){
    if(!*name)return NULL;
    for(unsigned i=0;i<hud22.count;i++)if(!strcasecmp(name,hud22.sprites[i].key))return hud22.sprites+i;
    return NULL;
}
static struct {unsigned count;Sprite22 sprites[160];vita2d_texture *sheet;} plmarks27;
static void load_marks27(void){
    if(campaign27!=3||plmarks27.sheet)return;
    FILE *f=fopen("ux0:data/postal2-vita/markspl27.bin","rb");
    if(!f)return;
    uint32_t h[4];
    int ok=fread(h,4,4,f)==4&&!memcmp(h,"P2PLM270",8)&&h[2]&&h[2]<=160&&h[3]==1024&&
        fread(plmarks27.sprites,60,h[2],f)==h[2];
    if(ok)for(unsigned i=0;i<h[2];i++){
        const Sprite22 *r=plmarks27.sprites+i;
        if(r->key[47]||!r->w||!r->h||r->u+r->w>1024||r->v+r->h>1024||!r->ow||!r->oh||r->ow>2048||r->oh>2048)ok=0;
    }
    if(ok){
        vita2d_texture *sheet=vita2d_create_empty_texture(1024,1024);
        if(sheet&&fread(vita2d_texture_get_datap(sheet),1,4194304,f)==4194304){
            vita2d_texture_set_filters(sheet,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
            plmarks27.sheet=sheet;plmarks27.count=h[2];
        }else if(sheet)vita2d_free_texture(sheet);
    }
    fclose(f);
}
static vita2d_texture *cross_sheet27;
static const Sprite22 crosses27[4]={
    {"hint_cross_1",0,0,64,32,64,32},{"hint_cross_2",0,32,64,32,64,32},
    {"hint_cross_3",0,64,32,32,32,32},{"hint_cross_4",0,96,64,32,64,32}
};
static void load_cross27(void){
    if(cross_sheet27)return;
    void *f=ui500_open(root500(),1,0);
    if(!f)return;
    char h[8];
    if(ui500_read(h,1,8,f)==8&&!memcmp(h,"P2CROSS7",8)){
        vita2d_texture *sheet=vita2d_create_empty_texture(64,128);
        if(sheet){
            uint32_t *p=vita2d_texture_get_datap(sheet);
            memset(p,0,32768);
            int ok=1;
            for(int y=0;y<128;y++){
                unsigned w=y>=64&&y<96?32:64;
                if(ui500_read(p+64*y,4,w,f)!=w){ok=0;break;}
            }
            if(ok){
                vita2d_texture_set_filters(sheet,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
                cross_sheet27=sheet;
            }else vita2d_free_texture(sheet);
        }
    }
    ui500_close(f);
}
static int writing27=-1;
static float ink27=1.f;
static void mark22(const char *key,float u,float v,float x,float y,float sx,float sy,float reveal){
    const Sprite22 *s=sprite22(key);
    vita2d_texture *sheet=hud22.sheet;
    if(campaign27==3&&*key)for(unsigned i=0;i<plmarks27.count;i++){
        if(!strcasecmp(key,plmarks27.sprites[i].key)){s=plmarks27.sprites+i;sheet=plmarks27.sheet;break;}
    }
    if(cross_sheet27&&*key)for(unsigned i=0;i<4;i++)if(!strcasecmp(crosses27[i].key,key)){s=crosses27+i;sheet=cross_sheet27;break;}
    if(s&&u>=0&&u<1024&&v>=0&&v<1024){
        float px=(u-x)*sx,py=(v-y)*sy;
        const float w=s->ow*sx,h=s->oh*sy;
        float l=fmaxf(px,0),t=fmaxf(py,0),r=fminf(px+w*reveal,725.33333f),b=fminf(py+h,544);
        if(r>l&&b>t)
            vita2d_draw_texture_part_scale(sheet,117.33333f+l,t,
                s->u+(l-px)*s->w/w,s->v+(t-py)*s->h/h,(r-l)*s->w/w,(b-t)*s->h/h,w/s->w,h/s->h);
    }
}
static struct {char pic[48];float x,y;} group66[6];
void scene_group66(unsigned i,const char *pic,float x,float y){
    if(i>=6)return;
    snprintf(group66[i].pic,sizeof group66[i].pic,"%.47s",leaf22(pic));
    group66[i].x=x;group66[i].y=y;
}
static void mission_map22(float x,float y,float sx,float sy){
    if(campaign27!=3&&writing27<0)for(unsigned j=0;j<6;j++)
        if(group66[j].pic[0])mark22(group66[j].pic,group66[j].x,group66[j].y,x,y,sx,sy,1.f);
    for(unsigned i=0;i<game.errand_count&&i<12;i++){
        SceneErrand *task=game.errands+i;ErrandMark22 *m=hud22.marks+i;
        if(!task->status || (writing27>=0&&(int)i>writing27))continue;
        float portion=writing27==(int)i?ink27:1.f;
        mark22(m->loc,m->x,m->y,x,y,sx,sy,clamp(portion*3,0,1));
        if(task->status==2&&(m->cx>0 || m->cy>0))mark22(m->cross,m->cx,m->cy,x,y,sx,sy,portion);
        if(i<7){
            Vec3 p=hud22.pos[i];
            if(p.x==0&&p.y==0)continue;
            mark22(m->label,p.x,p.y,x,y,sx,sy,clamp((portion-.22f)*1.282052f,0,1));
            if(task->status==2){
                char key[24];snprintf(key,sizeof key,"crossout_%u",1+i%4);
                mark22(key,p.x,p.y,x,y,sx,sy,portion);
            }
        }
    }
}
static void digits22(float x,float y,float size,const char *s,uint32_t color){
    ui_text(x+2,y+2,size,0xff000000,s);ui_text(x,y,size,color,s);
}
static const char *item_icon22(const char *raw,int auxiliary,char *out,size_t cap){
    const char *name=leaf22(raw);
    if(!*name||!strcasecmp(name,"None"))return "";
    char key[48]={0};int n=0;
    for(;*name&&n<46;name++)if(*name!=' '&&*name!='_'&&*name!='-')key[n++]=*name;
    if(n>=3&&!strcasecmp(key+n-3,"Inv"))key[n-=3]=0;
    if(n>=6&&!strcasecmp(key+n-6,"Weapon"))key[n-=6]=0;
    static const char *aliases[][2]={
        {"HandCuffs","icon_inv_emptyhands"},{"FakePhoto","lostdog_hud"},
        {"Nuke","icon_nuclear_launcher"},{"BoxLauncher","icon_weapon_launcher"},
        {"CopClothes","icon_inv_copuniform"},{"PoliceUniform","icon_inv_copuniform"},
        {"GimpClothes","icon_inv_gimpuniform"},{"DudeClothes","icon_inv_dudeuniform"},
        {"Doughnut","icon_inv_doughnut"},{"Donuts","icon_inv_doughnut"},{"DogTreat","icon_inv_dogtreats"},
        {"BodyArmor","icon_inv_kevlarheavy"},{"Kevlar","icon_special_vest"},{"FastFood","icon_inv_food"},
        {"Steak","icon_inv_steaks"},{"Parcel","icon_inv_package"},{"Pills","icon_inv_penicillin"},
        {"PLMap","icon_inv_map_pl"},{"Shocker","icon_weapon_tazer"},{"Clipboard","icon_inv_clipboard"},
        {"P2EHands","icon_inv_emptyhands"},{"GasCan","icon_weapon_gascan"},
        {"Radar","icon_inv_bass_sniffer"},{"RadarTarget","icon_inv_chompy"},{"Money","moneyinv"},{"Paycheck","icon_inv_paycheck"},{"Milk","milkinv"},{"MedKit","medkitinv"},
        {"Health","medkitinv"},{"Donut","icon_inv_doughnut"},{"HealthPipe","icon_inv_crack"},
        {"Matches","icon_inv_matches"},{"PLHands","icon_inv_emptyhands"},{"Hands","icon_inv_emptyhands"},{"EmptyHands","icon_inv_emptyhands"},{"Book","icon_inv_librarybook"},
        {"Tree","treeinv"},{"ChristmasTree","treeinv"},{"Gasoline","icon_weapon_gascan"},
        {"AssaultRifle","icon_weapon_machinegun"},{"RocketLauncher","icon_weapon_launcher"},
        {"PoliceBaton","icon_weapon_baton"},{"StunGun","icon_weapon_tazer"},{"SniperRifle","icon_weapon_rifle"}
    };
    for(unsigned i=0;i<sizeof aliases/sizeof aliases[0];i++)if(!strcasecmp(key,aliases[i][0]))return aliases[i][1];
    snprintf(out,cap,"icon_%s_%.32s",auxiliary?"inv":"weapon",key);
    return out;
}
// Layout measured in the owner's PostRender trace for a 960x544 canvas.
// The panel art and number glyphs are read from the same installation.

static int tile26(const char *name,float x,float y,float w,float h,uint32_t color){
    Sprite22 *r=sprite22(name);
    if(!r)return 0;
    vita2d_draw_texture_tint_part_scale(sheet42(r),x,y,r->u,r->v,r->w,r->h,w/r->w,h/r->h,color);
    return 1;
}
static void number26(const char *s,float mid,float y,int size){
    Sprite22 *glyphs[16];
    int n=0;float width=0;
    for(const unsigned char *p=(const unsigned char *)s;*p&&n<16;p++){
        char name[16];snprintf(name,sizeof name,"f%d_%u",size,(unsigned)*p);
        Sprite22 *g=sprite22(name);
        if(!g){digits22(mid-16,y,19,s,CREAM);return;}
        width+=g->w;glyphs[n++]=g;
    }
    const float scale=width>78?78/width:1;
    for(int pass=0;pass<2;pass++){
        float x=mid+27.2f-width*scale;
        if(!pass)x=roundf(x);
        for(int i=0;i<n;i++){
            Sprite22 *g=glyphs[i];
            vita2d_draw_texture_tint_part_scale(sheet42(g),x,pass?y:roundf(y),g->u,g->v,g->w,g->h,scale,scale,pass?0xff0a0ab4:0xb4191919);
            x+=g->w*scale;
        }
    }
}
static int special_icon85(const char *name,float cx,float y,float side){
    const char *cls=leaf22(name);
    int vase=!strcasecmp(cls,"VaseInv"),gary=!strcasecmp(cls,"LeprechaunGaryInv");
    if(!vase&&!gary)return 0;
    if(gary&&gary85){
        vita2d_draw_texture_tint_scale(gary85,cx-side*.5f,y,side/64.f,side/64.f,0xffffffff);
        return 1;
    }
    // Pixel rows use AABBGGRR. A hat also keeps the UI usable if the
    // holiday package is absent from the source installation.
    float unit=side/32.f;
    #define RECT85(x,t,w,h,c) solid(cx+((x)-16)*unit,y+(t)*unit,(w)*unit,(h)*unit,c)
    if(gary){
        RECT85(7,4,18,19,0xff194d13);RECT85(9,5,14,16,0xff3d9b21);
        RECT85(8,15,16,5,0xff161515);RECT85(13,14,6,7,0xff40c4ff);
        RECT85(15,16,2,3,0xff161515);RECT85(2,22,28,5,0xff226418);
    }else{
        RECT85(15,5,2,11,0xff4a932c);RECT85(9,9,14,3,0xff439836);
        RECT85(7,7,5,4,0xff227ecb);RECT85(20,6,6,5,0xff1820be);
        RECT85(12,2,8,7,0xff1814c6);RECT85(13,3,4,2,0xff8792ff);
        RECT85(9,13,14,3,0xffbc8c45);RECT85(11,16,10,3,0xff975e21);
        RECT85(8,19,16,8,0xffca8a3c);RECT85(10,27,12,3,0xffa77332);
        RECT85(11,19,4,7,0xffffedc2);RECT85(10,13,12,1,0xffe6ecff);
        RECT85(10,28,12,1,0xff50c8ed);
    }
    #undef RECT85
    return 1;
}
static void slot26(const char *name,int inventory,float center,float top){
    if(inventory&&special_icon85(name,center,top+11.33333f,45.33333f))return;
    char key[64];
    const char *raw=leaf22(name);
    if(!inventory && zipper34 && (!strcasecmp(raw,"UrethraWeapon")||!strcasecmp(raw,"Urethra")||!strcasecmp(raw,"MP_Urethra"))){
        const float h=45.33333f,w=h*.5f;
        vita2d_draw_texture_tint_part_scale(zipper34,center-w*.5f,top+36.26667f-h*.5f,0,0,128,256,w/128.f,h/256.f,0xffdcdcdc);
        return;
    }
    const char *lookup=inventory?state42.item:state42.weapon;
    if(!sprite22(lookup))lookup=item_icon22(name,inventory,key,sizeof key);
    Sprite22 *s=sprite22(lookup);
    if(!s){
        char fallback[12];snprintf(fallback,sizeof fallback,"%.10s",leaf22(name));
        float w=0;const char *it=fallback;
        while(*it)w+=advances[glyph(&it)]*13.f/23.f;
        digits22(fmaxf(2,center-.5f*w),top+26,13,fallback,CREAM);
        return;
    }
    float ratio=(float)s->ow/s->oh;
    float w=fminf(120.f,45.33333f*ratio),h=w/ratio;
    float x=inventory?center-22.66667f-(ratio-1.f)*64.f:center-w*.5f;
    float y=inventory?top+11.33333f+state42.offset*s->oh:top+36.26667f-h*.5f;
    tile26(lookup,x,y,w,h,0xffdcdcdc);
}
static void cop_hint010b(float right,float y,const char *message){
    static const char throw_weapon[]="%KEY_ThrowWeapon%";
    char source[768],text[768];
    const char *token=strstr(message,throw_weapon);
    if(token&&strlen(message)<sizeof source){
        const size_t prefix=(size_t)(token-message);
        memcpy(source,message,prefix);
        source[prefix]='\x1f';
        strcpy(source+prefix+1,token+sizeof throw_weapon-1);
        bindings61(text,sizeof text,source);
        char *button=strchr(text,'\x1f');
        if(button&&strlen(text)+3<sizeof text){
            // FontInfo reserves four spaces before overlaying the button texture.
            memmove(button+4,button+1,strlen(button+1)+1);
            memset(button,' ',4);
            if(hud_hint_draw010b(right,y,text,button))return;
        }
    }
    bindings61(text,sizeof text,message);
    if(*text)hud_hint010b(right,y,text);
}
static void draw_status42(void){
    if(state42.armor>0){
        char text[16];snprintf(text,sizeof text,"%d",state42.armor);
        const char *vest=sprite22(state42.vest)?state42.vest:state42.armor>100?"icon_inv_kevlarheavy":"icon_special_vest";
        tile26(vest,846.6f,232.9f,27.2f,27.2f,0xffdcdcdc);
        float width=0;
        for(char *p=text;*p;p++){char key[16];snprintf(key,sizeof key,"f19_%u",(unsigned char)*p);Sprite22 *g=sprite22(key);if(g)width+=g->w;}
        number26(text,864.5f-27.2f+width*.5f,259.88f,19);
    }
    const float wanted_left=874.93f;
    if(state42.wanted>0){
        tile26("icon_inv_badge",wanted_left,287.41f,45.333f,45.333f,0xffdcdcdc);
        tile26("icon_inv_badge_slider",882.19f,326.4f,31.779f*state42.wanted,2.833f,0xffdcdcdc);
    }
    if(state42.hint==6){
        char line[768];
        bindings61(line,sizeof line,english27||!state42.second[0]?state42.first:state42.second);
        if(*line)inventory_hint93c(0,line);
    }else if(state42.hint==5){
        for(int i=0;i<2;i++){
            char line[768];
            bindings61(line,sizeof line,i?state42.second:state42.first);
            if(*line)inventory_hint93c(i,line);
        }
    }else if(state42.hint==4){
        char key[56],line[768];
        snprintf(key,sizeof key,"%.47s.offer",state42.second);
        bindings61(line,sizeof line,localized_text42(key,state42.first));
        if(*line)inventory_hint93c(0,line);
    }else if(state42.hint)for(int i=0;i<(state42.hint==3?1:2);i++){
        char key[56];snprintf(key,sizeof key,"%s.%d",state42.class_name,state42.hint+i);
        const char *fallback=i?state42.second:state42.first;
        const char *msg=localized_text42(key,fallback);
        if(!english27&&msg==fallback&&*fallback){
            if(state42.hint==1&&(!strcasecmp(state42.class_name,"HandsWeaponLeft")
               ||!strcasecmp(state42.class_name,"HandsWeaponSS")
               ||!strcasecmp(state42.class_name,"P2EHandsWeapon")))
                msg=localized_text42(i?"handsweapon.2":"handsweapon.1",fallback);
            if(msg==fallback&&(state42.hint==3||(!i&&strstr(fallback,"%KEY_ThrowWeapon%"))))
                msg=localized_text42(state42.hint==3?"p2weapon.3":"p2weapon.1",fallback);
        }
        // P2HUD.DrawPlayerWantedStatus uses the badge left edge, then
        // adds Scale * (WantedBar.USize / 7). The 4/7 integer term is zero.
        const float y=floorf(544.f*(.570f+(i?0.f:-.030f)))-1.f;
        if(*msg)cop_hint010b(wanted_left,y,msg);
    }
    float fade=clamp((expire42-state42.clock)/3.f,0.f,1.f);
    if(fade>0&&pickup42[0]){
        uint32_t alpha=(uint32_t)(255.f*fade)<<24;
        float width=0;
        const unsigned char *widths=fancy27?widths27:advances;
        vita2d_texture *font=fancy27?fancy27:font21;
        for(const char *p=pickup42;*p;)width+=widths[glyph(&p)];
        float size=fminf(21.f,820.f*23.f/fmaxf(1.f,width));
        drawtext27(font,widths,18.9f,rows85(28)+1.5f,size,alpha|0x191919,pickup42);
        drawtext27(font,widths,17.4f,bottom85,size,alpha|0x0a0ab4,pickup42);
    }
    draw_transition45();
}
static unsigned splats68,tried68;
static vita2d_texture *clothing68[2];
void scene_splats68(unsigned ids){splats68=ids;}
static void prepare_clothing68(void){
    if(!splats68||tried68)return;
    Image65 jobs[2]={0};
    clothing68[0]=job65(jobs,"nathans.Inventory.b_Star_Shield",128,128);
    clothing68[1]=job65(jobs+1,"nathans.Inventory.b_Spike_Collar",128,128);
    tried68=1;
    retail_art65(root500(),jobs,2);
}
static void splat68(int section,const char *fallback,float x,float y,float side,uint32_t tone){
    unsigned k=(splats68>>(section*2))&3;
    if(k>0&&k<=2&&clothing68[k-1])
        vita2d_draw_texture_tint_part_scale(clothing68[k-1],x,y,0,0,128,128,side/128,side/128,tone);
    else tile26(fallback,x,y,side,side,tone);
}
// P2HUD.DrawHealthAndArmor, 4:3 canvas width / 1024.
// Size the original texture, not the packed atlas rectangle.
static void heart93(float x,float y,float scale,float px,float py,int health,int catnip){
    Sprite22 *r=sprite22("heartinv");
    if(!r || r->ow<=0 || r->oh<=0)return;
    if(!isfinite(px)||!isfinite(py)||px<=0||py<=0){px=1.f;py=.25f;}
    const float w=scale*(r->ow-(int)r->ow/4+px*(64.f/r->oh)*r->ow);
    const float h=scale*(r->oh-(int)r->oh/4+py*64.f);
    unsigned hp=health<0?0:health>100?100:(unsigned)health;
    unsigned tone=55u+2u*hp;
    uint32_t color=0xff000000u|(155u+hp)|(tone<<8)|(catnip?0u:tone<<16);
    tile26("heartinv",x-w*.5f,y-h*.5f,w,h,color);
}
static void draw_hud22(void){
    timer41_draw();
    const float right=897.6f, item=right;
    const float side=90.66667f, a=31.91466f,b=a+81.6f,c=b+81.6f;
    const uint32_t tone=0xffdcdcdc;
    char label[32];
    splat68(1,"bloodsplat-2",right-side*.5f,c,side,tone);
    heart93(right,c+36.267f,side/128.f,state42.heart_x,state42.heart_y,game.health,state42.heart_catnip);
    if(game.health<0)strcpy(label,"--");else snprintf(label,sizeof label,"%ld",(long)game.health);
    number26(label,right,c+60.48445f,24);
    draw_status42();
    int hands=!game.item[0]||!strcasecmp(game.item,"Hands")||!strcasecmp(game.item,"EmptyHands")||
              !strcasecmp(game.item,"Empty Hands")||!strcasecmp(game.item,"None");
    if(!hands && sight27 && !scoped414){
        if(reticles48)draw_reticle48(style27,alpha27,272);
        else cached_reticle27(style27<=3?style27:1,alpha27);
    }
    splat68(2,"bloodsplat-3",right-side*.5f,a,side,tone);
    slot26(hands?"Hands":game.item,0,right,a);
    if(*state42.ammo&&!hands)number26(state42.ammo,right,a+45.37f,19);
    if(hud22.item[0]&&strcasecmp(hud22.item,"None")){
        splat68(0,"bloodsplat-1",item-side*.5f,b,side,tone);
        slot26(hud22.item,1,item,b);
        if(*state42.amount)number26(state42.amount,item,b+60.48445f,19);
    }
}
static void document22(void){
    begin(NULL,960,544,0xff000000);
    const float area=512.f;

    if(hud22.paper&&hud22.paper_day>=0)
        vita2d_draw_texture_part_scale(hud22.paper,117.33333f,0,0,0,area,area,725.33333f/area,544/area);
    else ui_text(165,226,20,CREAM,L27("Выпуск не найден","Issue missing"));
    finish21(1);
}



