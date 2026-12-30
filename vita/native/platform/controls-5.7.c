static int classic28,skip28,accepted28=-1;
static const char *campaign28(int c){
    static const char *ru[]={"POSTAL 2","Апокалипсис","Неделя в Раю","Paradise Lost"};
    return english27?campaigns27[c]:ru[c];
}
static const char *detail28(int c){
    static const char *ru[]={"Играть с понедельника по пятницу.","Играть в субботу и воскресенье.","Играть все семь дней подряд.","Начать дополнение Paradise Lost."};
    static const char *en[]={"Play Monday through Friday only.","Play Saturday and Sunday only.","Play all seven days.","Play the Paradise Lost expansion."};
    return english27?en[c]:ru[c];
}
typedef struct {char title[96],ok[96],cancel[96],body[3072];} Note79h;
static struct {char names[16][96]; Note79h note[4];} diff79h;
_Static_assert(sizeof diff79h==14976,"difficulty stream ABI");
static const char *difficulty_name413(int level){
    if((unsigned)level>=16)return "";
    if(diff79h.names[level][0])return diff79h.names[level];
    static const char *ru[]={"Режим Либермана","Слишком легкая","Очень легкая","Легкая","Лечебная","Средняя","Агрессивная","Тяжелая","Очень тяжелая","Маниакальная","Мир Хестона","Безумная","Они ненавидят меня","POSTAL","Невозможная","Нелепая"};
    static const char *en[]={"Liebermode","Too Easy","Very Easy","Easy","Remedial","Average","Aggressive","Hard","Very Hard","Manic","Hestonworld","Insane-o","They Hate Me","POSTAL","Impossible","Ludicrous"};
    return english27?en[level]:ru[level];
}
static const char *difficulty28(void){
    return difficulty_name413(level27);
}

/* Native-size Vita diagram and the player's own P2Misc sheet. */
static vita2d_texture *guide28;
static int guide_error28,guide_stock75b;
static void release_guide28(void){
    if(guide28){vita2d_wait_rendering_done();vita2d_free_texture(guide28);guide28=NULL;}
    guide_error28=guide_stock75b=0;
}
/* Reletter only the inked areas of the player's sheet. This runs once when
   loading the diagram. No second atlas, texture readback or per-frame work. */
static void guide_line91(uint32_t *sheet, int stride, int left, int top, int width, int height,
                         const char *line, int gold) {
    const uint32_t *atlas=vita2d_texture_get_datap(fancy27);
    int pitch=vita2d_texture_get_stride(fancy27)/4;
    int advance=0,ymin=32,ymax=-1;
    for(const char *p=line;*p;){
        int g=glyph(&p);
        advance+=widths27[g];
        if(!g)continue;
        const uint32_t *cell=atlas+(g/16)*32*pitch+(g%16)*32;
        for(int y=0;y<32;y++)for(int x=0;x<32;x++)if(cell[y*pitch+x]>>24>60){
            if(y<ymin)ymin=y;
            if(y>ymax)ymax=y;
        }
    }
    if(!advance||ymax<ymin)return;
    for(int pass=0;pass<2;pass++){
        int pos=0;
        for(const char *p=line;*p;){
            int g=glyph(&p);
            int start=pos*width/advance;
            pos+=widths27[g];
            if(!g)continue;
            int w=pos*width/advance-start;
            const uint32_t *cell=atlas+(g/16)*32*pitch+(g%16)*32;
            for(int y=0;y<height;y++)for(int x=0;x<w;x++){
                unsigned coverage=0;
                for(int sy=1;sy<4;sy+=2)for(int sx=1;sx<4;sx+=2){
                    int u=1+(4*x+sx)*widths27[g]/(4*w);
                    int v=ymin+(4*y+sy)*(ymax-ymin+1)/(4*height);
                    coverage+=cell[v*pitch+(u>31?31:u)]>>24;
                }
                unsigned alpha=(coverage+2)/4;
                if(!alpha)continue;
                int dx=left+start+x+!pass,dy=top+y+!pass;
                uint32_t *dst=sheet+stride*dy+dx;
                unsigned ink=pass?(gold?0xff20bdfeu:0xff1010dcu):0xff030305u;
                uint32_t px=0xff000000u;
                for(int shift=0;shift<24;shift+=8){
                    unsigned a=(ink>>shift)&255,b=(*dst>>shift)&255;
                    px|=((a*alpha+b*(255-alpha)+127)/255)<<shift;
                }
                *dst=px;
            }
        }
    }
}
static void guide_header91(uint32_t *sheet,int stride,int en){
    /* Clear lettering with nearby unprinted grain. Leave the stamp, its
       edges and the underline in place, including the original shading. */
    /* Mark before filling, so that a replaced pixel cannot grow the mask.
       Only the rows with printed text are touched. Sample from directly
       above the lettering, keeping the original horizontal colour ramp. */
    unsigned char mask[960];
    for(int y=78;y>=20;y--){
        int left=y<60?261:201;
        memset(mask,0,sizeof mask);
        for(int x=left;x<960-left;x++){
            for(int row=y-2;row<=y;row++){
                uint32_t c=sheet[row*stride+x];
                int r=c&255,g=(c>>8)&255;
                if(r>52 && (row<60?g>26:r>g+24)){
                    for(int k=x-2;k<=x+2;k++)mask[k]=1;
                    break;
                }
            }
        }
        for(int x=left-2;x<962-left;x++)if(mask[x]){
            int sy=2+(y-20)%17;
            sheet[y*stride+x]=sheet[sy*stride+x];
        }
    }
    guide_line91(sheet,stride,317,27,326,30,en?"HOW TO PLAY":"КАК ИГРАТЬ",1);
    guide_line91(sheet,stride,241,64,478,11,en?
        "\"The best product ever foisted on the consumer\"":
        "\"Лучший продукт, когда-либо навязанный потребителю\"",0);
    if(en){
        for(int y=38;y<=46;y++)for(int x=135;x<=155;x++)
            sheet[y*stride+x]=sheet[y*stride+165+x%16];
        guide_line91(sheet,stride,136,39,19,7,"YRS",0);
    }
}
static void load_diagram75b(void){
    if(guide28||guide_error28)return;
    int textureLang91=bank_language85("Textures/P2Misc.utx",13843962L,13844330L);
    int titleEn91=textureLang91?textureLang91==2:!!english27;
    Stream53c *stream=ui500_open(root500(),9,portEnglish91());
    vita2d_texture *tex=stream?vita2d_create_empty_texture(960,544):NULL;
    unsigned char *dst=tex?vita2d_texture_get_datap(tex):NULL;
    int pitch=tex?vita2d_texture_get_stride(tex):0;
    unsigned char stock=0;
    int ok=dst&&pitch>=3840;
    if(ok&&pitch==3840)ok=ui500_read(dst,1,3840*544,stream)==3840*544;
    else if(ok)for(int y=0;y<544&&ok;y++)ok=ui500_read(dst+(size_t)y*pitch,1,3840,stream)==3840;
    ok=ok&&ui500_read(&stock,1,1,stream)==1;
    if(stream)ui500_close(stream);
    if(!ok){
        if(tex)vita2d_free_texture(tex);
        guide_error28=1;
        runtime_console_line("GUIDE75B sheet allocation or read failed");
        return;
    }
    vita2d_texture_set_filters(tex,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    if(stock && titleEn91!=portEnglish91() && fancy27){
        guide_header91((uint32_t*)dst,pitch/4,portEnglish91());
        runtime_console_line("GUIDE91 localized title over client sheet");
    }
    guide28=tex;guide_stock75b=stock;
    runtime_console_line("GUIDE75B diagram ready");
}
static void guide_screen28(int sel,int starting){
    load_diagram75b();
    begin(NULL,960,544,0xff0a0c1d);
    if(!p2_active75())return;
    if(guide28){
        vita2d_draw_texture_scale(guide28,0,0,1,1);
        unsigned amber=0xff44ceff;
        if(!guide_stock75b)caption27(480,20,36,710,.5f,amber,PORT91("КАК ИГРАТЬ","HOW TO PLAY"),1);
        caption27(368,84,20,160,.5f,amber,"PS VITA",1);
        caption27(821,86,19,198,.5f,amber,PORT91("ИНТЕРФЕЙС","INTERFACE"),1);
        caption27(362,343,19,312,.5f,amber,PORT91("СЕНСОРНЫЙ ЭКРАН","TOUCHSCREEN"),1);
        if(logo21)vita2d_draw_texture_scale(logo21,284,190,168.f/1024,168.f/1024);
        else caption27(368,194,26,174,.5f,focus28,"POSTAL 2",1);
    }else{
        caption27(480,180,25,864,.5f,CREAM,PORT91("Не удалось открыть схему управления","Controls diagram unavailable"),1);
        caption27(480,227,19,846,.5f,CREAM,PORT91("Откройте её в настройках управления.","Open it again in Controls."),0);
    }
    if(starting)menu_text418(832,465,24,119,0,sel==0?MENU_TEXT_SELECTED:MENU_TEXT_ACTION,PORT91("Старт","Start"));
    menu_text418(832,501,24,119,0,sel||!starting?MENU_TEXT_SELECTED:MENU_TEXT_ACTION,PORT91("Назад","Back"));
    finish21(1);
}


static int ready28(int c){
    if(c==3&&(!exists27("ux0:data/postal2-vita/game/PL/System/PLGame.u")||!scene_available("pl-highlands"))){
        why27=L27("Для Paradise Lost нужны файлы дополнения.","Paradise Lost requires the DLC files.");return 0;
    }
    if(!scene_available(c==1?"hospital":c==3?"pl-highlands":"suburbs-3")){
        why27=L27("Нет стартовой локации. Проверьте файлы игры.","Starting level is missing. Check game files.");return 0;
    }
    map_day=-1;ref_count=0;return 1;
}
static vita2d_texture *checks91,*slider012;
static void init_checks91(void){
    if(checks91)return;
    Stream53c *stream=ui500_open(root500(),23,0);
    if(stream){
        checks91=vita2d_create_empty_texture(16,64);
        if(checks91&&ui500_read(vita2d_texture_get_datap(checks91),1,4096,stream)!=4096){
            vita2d_free_texture(checks91);checks91=NULL;
        }
        if(checks91){
            slider012=vita2d_create_empty_texture(16,16);
            if(slider012&&ui500_read(vita2d_texture_get_datap(slider012),1,1024,stream)!=1024){
                vita2d_free_texture(slider012);slider012=NULL;
            }
            if(slider012)vita2d_texture_set_filters(slider012,SCE_GXM_TEXTURE_FILTER_POINT,SCE_GXM_TEXTURE_FILTER_POINT);
        }
        ui500_close(stream);
        runtime_console_line(slider012?"SLIDER012 P2LookAndFeel HLine + BevelUp":"SLIDER012 fallback");

    }
    if(checks91)vita2d_texture_set_filters(checks91,SCE_GXM_TEXTURE_FILTER_POINT,SCE_GXM_TEXTURE_FILTER_POINT);
    runtime_console_line(checks91?"CHECK91 P2LookAndFeel 4x16x16":"CHECK91 missing texture, using text");
}
static void checkbox91(int x,int y,int yes,int disabled){
    if(checks91){
        int tile=2*!!disabled+!!yes;
        vita2d_draw_texture_part_scale(checks91,x,y,0,tile*16,16,16,1.f,1.f);
    }else{
        caption27(x,y,15,56,0,disabled?0xff999999u:0xffffffffu,yes?L27("Вкл","On"):L27("Выкл","Off"),0);
    }
}
