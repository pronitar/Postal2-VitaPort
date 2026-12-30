// The mask is composited once by Prepare from the two retail imports.
// Draw below the regular HUD, just like RenderOverlays before PostRender.
static vita2d_texture *scope_mask414(int warming){
    static vita2d_texture *mask;
    static int attempted;
    if(!mask&&!attempted){
        attempted=!warming;
        Stream53c *native=ui500_open(root500(),12,0);
        char tag[8];
        if(native&&ui500_read(tag,1,8,native)==8&&!memcmp(tag,"P2SCP414",8)){
            mask=vita2d_create_empty_texture(960,544);
            if(mask&&ui500_read(vita2d_texture_get_datap(mask),4,960*544,native)!=960*544){
                vita2d_free_texture(mask);
                mask=NULL;
            }
        }
        if(native)ui500_close(native);
        if(!mask&&!warming)runtime_console_line("SCOPE414 missing mask or insufficient memory");
    }
    return mask;
}
static void draw_scope414(void){
    scoped414=0;
    if(!fx30.scope414)return;
    vita2d_texture *mask=scope_mask414(0);
    if(!mask)return;
    scoped414=1;
    vita2d_draw_texture(mask,0,0);
    if(fx30.scope_alpha414)vita2d_draw_rectangle(0,0,960,544,fx30.scope_alpha414<<24);
}
/* This is an optional GPU allocation, so a healthy newlib heap alone
   is insufficient. Leave the staging area untouched on either shortage. */
static void warm_graphics414(void){
    SceKernelFreeMemorySizeInfo mem;
    mem.size=sizeof mem;
    if(!preload_room49(3u*1024*1024) || sceKernelGetFreeMemorySize(&mem)!=0 ||
       mem.size_cdram<52*1024*1024 || mem.size_user<64*1024*1024){
        runtime_console_line("PRE414 defer GPU textures");
        return;
    }
    int scope=scope_mask414(1)!=NULL;
    /* FX textures come from the selected retail loader after the campaign is chosen. */
    runtime_console_line(scope?"PRE422 scope ready":"PRE422 scope deferred");
}
