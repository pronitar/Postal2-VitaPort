/* Menu text uses one typeface and one palette per role. Call menu_text418 for
   screen text and menu_widths418 to measure or wrap the same role. */
typedef enum {
    MENU_TEXT_ACTION, MENU_TEXT_SELECTED, MENU_TEXT_INFO,
    MENU_TEXT_META, MENU_TEXT_CONTROL, MENU_TEXT_ERROR,
    MENU_TEXT_DENSE, MENU_TEXT_DENSE_SELECTED, MENU_TEXT_FOOTER
} MenuTextRole418;

static vita2d_texture *plain418;
static unsigned char plain_widths418[192];

static vita2d_texture *plain65;
static unsigned char widths65[192];
static void load_plain65(void);
static void load_plain418(void){
    if(plain418)return;
    load_plain65();
    if(plain65){
        plain418=plain65;
        memcpy(plain_widths418,widths65,sizeof widths65);
        return;
    }
    enum { pixels=512*384 };
    FILE *f=fopen("app0:font-menu-4.18.bin","rb");
    if(!f)return;
    unsigned char widths[192];
    int ok=!fseek(f,0,SEEK_END)&&ftell(f)==192L+pixels&&!fseek(f,0,SEEK_SET)&&
        fread(widths,1,sizeof widths,f)==sizeof widths&&
        fread(font_bits,1,pixels,f)==pixels&&fgetc(f)==EOF&&!ferror(f);
    fclose(f);
    if(!ok)return;
    for(unsigned i=0;i<161;i++)if(!widths[i]||widths[i]>32)return;
    unsigned has_ink=0;
    for(unsigned i=0;i<pixels;i++)has_ink|=font_bits[i];
    if(!has_ink)return;
    vita2d_texture *texture=vita2d_create_empty_texture(512,384);
    if(!texture)return;
    uint32_t *p=vita2d_texture_get_datap(texture);
    for(unsigned i=0;i<pixels;i++)p[i]=0x00ffffffu|((uint32_t)font_bits[i]<<24);
    vita2d_texture_set_filters(texture,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    memcpy(plain_widths418,widths,sizeof widths);
    plain418=texture;
}

static vita2d_texture *menu_font418(MenuTextRole418 role){
    if(plain418&&role!=MENU_TEXT_ACTION&&role!=MENU_TEXT_SELECTED)return plain418;
    return fancy27?fancy27:font21;
}

static const unsigned char *menu_widths418(MenuTextRole418 role){
    vita2d_texture *font=menu_font418(role);
    if(font==plain418&&plain418)return plain_widths418;
    return font==fancy27&&fancy27?widths27:advances;
}

static float menu_span418(float size,MenuTextRole418 role,const char *label){
    const unsigned char *width=menu_widths418(role);
    float span=0;
    for(const char *p=label;p&&*p;)span+=width[glyph(&p)];
    return span*size/23.f;
}

static void menu_text418(float x,float y,float size,float limit,float anchor,MenuTextRole418 role,const char *label){
    static const uint32_t colors[]={
        [MENU_TEXT_ACTION]=MENU_IDLE47, [MENU_TEXT_SELECTED]=MENU_FOCUS47,
        [MENU_TEXT_INFO]=0xff0a0aefu, [MENU_TEXT_META]=0xff0909e2u,
        [MENU_TEXT_CONTROL]=MENU_FOCUS47, [MENU_TEXT_ERROR]=MENU_ERROR47,
        [MENU_TEXT_DENSE]=0xff0808bdu, [MENU_TEXT_DENSE_SELECTED]=MENU_FOCUS47,
        [MENU_TEXT_FOOTER]=0xff0808ffu
    };
    float span=menu_span418(size,role,label);
    if(span<=0)return;
    if(span>limit){size*=limit/span;span=limit;}
    x-=anchor*span;
    vita2d_texture *font=menu_font418(role);
    const unsigned char *width=menu_widths418(role);
    if(role==MENU_TEXT_ACTION||role==MENU_TEXT_SELECTED){
        float off=size>21?1.5f:1.f;
        drawtext27(font,width,x-.65f,y-.65f,size,MENU_EDGE47,label);
        drawtext27(font,width,x+off,y+off,size,0xff0a0a0a,label);
    }else if(role==MENU_TEXT_FOOTER){
        drawtext27(font,width,x-1,y,size,0xff101010u,label);
        drawtext27(font,width,x+1,y+1,size,0xff101010u,label);
    }else{
        const float edge=.8f;
        drawtext27(font,width,x-edge,y,size,MENU_EDGE47,label);
        drawtext27(font,width,x+edge,y,size,MENU_EDGE47,label);
        drawtext27(font,width,x,y-edge,size,MENU_EDGE47,label);
        drawtext27(font,width,x,y+edge,size,MENU_EDGE47,label);
    }
    drawtext27(font,width,x,y,size,colors[role],label);
}