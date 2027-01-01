/* Shell.MenuGame. Both input and paint consume the same filtered actions. */
enum Pause79f { P_CHEAT79F,P_SAVE79F,P_LOAD79F,P_OPTIONS79F,P_AWARDS79F,P_QUIT79F,P_DESKTOP79F,P_RESUME79F };
static int desktop79f;
static char shell79f[16][192];
static vita2d_texture *brand79f;
static void init_pause79f(void){
    loadslot66();
    Stream53c *f=ui500_open(root500(),20,0);
    if(f){
        if(ui500_read(shell79f,1,sizeof shell79f,f)!=sizeof shell79f)memset(shell79f,0,sizeof shell79f);
        ui500_close(f);
    }
    if(!brand79f&&boot_available51(2)){
        f=ui500_open(root500(),21,0);
        if(f){
            brand79f=vita2d_create_empty_texture(256,128);
            if(brand79f){
                if(ui500_read(vita2d_texture_get_datap(brand79f),1,131072,f)!=131072){
                    vita2d_free_texture(brand79f);brand79f=NULL;
                }else vita2d_texture_set_filters(brand79f,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
            }
            ui500_close(f);
        }
    }
    char info[110];int n=0;for(int i=0;i<15;i++)n+=!!shell79f[i][0];
    snprintf(info,sizeof info,"SHELL79F rows=%d moved=%d complete=%d fancy=%d/%d",n,!!shell79f[15][0],!!brand79f,!!fancy27,!!slotfont66);
    runtime_console_line(info);
}
static const char *label79f(int i){
    static const char *ru[]={"Читы","Сохранить игру","Загрузить игру","Опции","Достижения","Выйти",
        "Выйти на рабочий стол","Продолжить игру","Различные читы для дополнительного удовольствия!",
        "Просмотреть супер-крутые достижения!","Недоступно во время ролика!","Недоступно в этом состоянии",
        "Вы уверены, что хотите выйти?","Да","Нет"};
    static const char *en[]={"Cheats","Save Game","Load Game","Options","Achievements","Quit Game",
        "Quit to Desktop","Resume Game","Grant yourself various cheats for extra fun!","View achievements!",
        "Not available during cinematic","Not available in this state","Are you sure you want to quit?","Yes","No"};
    return shell79f[i][0]?shell79f[i]:L27(ru[i],en[i]);
}
static void panel_text79f(float x,float y,float size,float limit,float anchor,uint32_t color,const char *s,int heading){
    if(heading||size>=21||!slotfont66){caption27(x,y,size,limit,anchor,color,s,1);return;}
    float w=0;
    for(const char *p=s;*p;)w+=slotwidth66[glyph(&p)];
    if(w<=0)return;
    float scale=fminf(size/17.f,limit/w);
    x=roundf(x-w*scale*anchor);
    y=roundf(y+2.f);
    drawtext27(slotfont66,slotwidth66,x+1,y+1,23*scale,0xff0a0a0a,s);
    drawtext27(slotfont66,slotwidth66,x,y,23*scale,color,s);
}
static int pause_actions79f(int ids[8]){
    int n=0;
    if(cheats_open212())ids[n++]=P_CHEAT79F;
    ids[n++]=P_SAVE79F;ids[n++]=P_LOAD79F;ids[n++]=P_OPTIONS79F;
    if(!shell79f[15][0])ids[n++]=P_AWARDS79F;
    ids[n++]=P_QUIT79F;ids[n++]=P_DESKTOP79F;ids[n++]=P_RESUME79F;
    return n;
}
static int blocked79f(int action){
    if((context76==1||context76==2)&&action>=P_SAVE79F&&action<=P_OPTIONS79F)return 10;
    if(action==P_SAVE79F&&game.health<=0)return 11;
    return 0;
}
static void pause_back79f(void){
    begin(NULL,960,544,0xff000000);
    int q=last_rendered_mode;
    if(q>=0&&q<4&&target[q])vita2d_draw_texture_scale(target[q],0,0,960.f/width22[q],544.f/height22[q]);
}
static int pause_menu79f(int sel,int paint){
    int ids[8],n=pause_actions79f(ids);
    if(!paint)return n;
    pause_back79f();
    /* PC v5100 MenuGame measured at 1024 x 768. Fit by height on the widescreen Vita. */
    const float top=roundf(296-(n-1)*19.5f);
    if(brand79f)vita2d_draw_texture_scale(brand79f,340,top-89,280.f/256,70.f/128);
    else if(logo21)vita2d_draw_texture_scale(logo21,408,top-81,.140625f,.140625f);
    int hint=-1;
    for(int k=0;k<n;k++){
        int id=ids[k],disable=blocked79f(id);
        unsigned color=disable==11?MENU_IDLE47:disable?0xff898989u:k==sel?0xff5151ffu:MENU_IDLE47;
        caption27(480,top+39*k-14,21,824,.5f,color,label79f(id),1);
        if(k==sel)hint=disable?disable:id==P_CHEAT79F?8:id==P_AWARDS79F?9:-1;
    }
    if(hint==11){
        /* The unavailable save hint is plain, left aligned and drawn once. */
        vita2d_texture *font=plain418?plain418:plain93c?plain93c:font21;
        const unsigned char *width=plain418?plain_widths418:plain93c?advances93c:advances;
        drawtext27(font,width,224.f,437.f,16.f,0xffc0c0c0u,label79f(hint));
    }else if(hint>=0)panel_text79f(480,top+39*(n-1)+20,17,850,.5f,0xffcacaca,label79f(hint),0);
    finish21(1);
    return n;
}
static int pause_confirm79f(int sel,int paint){
    if(paint){
        pause_back79f();
        caption27(480,215,21,880,.5f,MENU_IDLE47,label79f(12),1);
        for(int i=0;i<2;i++)caption27(480,248+i*25,21,490,.5f,i==sel?0xff5151ffu:MENU_IDLE47,label79f(13+i),1);
        finish21(1);
    }
    return 2;
}
