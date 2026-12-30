/* MapScreen.RevealErrands, captured at 960 x 544. Original map atlas
   coordinates are used even after SendPlayerTo detached TheGameState. */
extern void audio_check33(void);
extern void audio_music34(int),audio_paper34(void);
static int writing33=-1;
static float portion33;
static void arrow33(float x,float y,float yaw,float sx,float sy){
    float dx=cosf(yaw)*sx,dy=sinf(yaw)*sy,mag=sqrtf(dx*dx+dy*dy);
    if(!(mag>0)||!isfinite(mag))return;
    dx/=mag;dy/=mag;
    // Two nested chevrons. The rotation pivot is the player's map position.
    vita2d_color_vertex *v=vita2d_pool_memalign(12*sizeof(*v),8);
    if(!v)return;
    for(int layer=0;layer<2;layer++){
        float front=layer?12.f:16.f,tail=layer?-8.f:-12.f;
        float back=layer?-3.5f:-6.f,wing=layer?7.f:10.5f;
        unsigned tint=layer?ACCENT:0xff131311;
        for(int half=0;half<2;half++){
            float side=half?-wing:wing;
            vita2d_color_vertex *p=v+6*layer+3*half;
            p[0]=(vita2d_color_vertex){x+front*dx,y+front*dy,.5f,tint};
            p[1]=(vita2d_color_vertex){x+tail*dx-side*dy,y+tail*dy+side*dx,.5f,tint};
            p[2]=(vita2d_color_vertex){x+back*dx,y+back*dy,.5f,tint};
        }
    }
    vita2d_draw_array(SCE_GXM_PRIMITIVE_TRIANGLES,v,12);
}
static void opening_marks33(float sx,float sy){
    static const char labels[3][24]={"PickupCheck_text","CashCheck_text","GetMilk_text"};
    static const char spots[3][24]={"PickupCheck_here","CashCheck_here","GetMilk_here"};
    static const unsigned pos[3][2]={{621,246},{523,560},{660,432}};
    if(writing33==6)return;
    for(int i=0;i<3;i++){
        Vec3 label=hud22.pos[i];
        if(writing33>=2*i)mark22(labels[i],label.x,label.y,0,0,sx,sy,writing33==2*i?portion33:1);
        if(writing33>=2*i+1)mark22(spots[i],pos[i][0],pos[i][1],0,0,sx,sy,writing33==2*i+1?portion33:1);
    }
}
static void world21(void);
static void intro_map27(void){
    // Full native render_hud trace: text, remark, location, next errand.
    // Wait for the selected bank's clip, including longer localized speech.
    static const struct { char key[44]; int mark; unsigned fallback_ms; } cues[]={
        {"MiscSounds.Map.MapUncrumple",6,1050},
        {"DudeDialog.dude_map_getcheck",0,1334},
        {"DudeDialog.dude_map_foundrws",1,4340},
        {"DudeDialog.dude_map_cashcheck",2,1993},
        {"DudeDialog.dude_map_loc2",2,640},
        {"DudeDialog.dude_map_found3",3,1790},
        {"DudeDialog.dude_map_getmilk",4,918},
        {"DudeDialog.dude_map_loc4",4,1070},
        {"DudeDialog.dude_map_found1",5,1300}
    };
    vita2d_wait_rendering_done();
    if(!ui_read_map(0))return;
    audio_pause(1);
    audio_music34(sound_on&&volume27);
    SceCtrlData pad={0};
    sceCtrlPeekBufferPositive(0,&pad,1);
    uint32_t was=pad.buttons;
    const unsigned accelerate=SCE_CTRL_SELECT|SCE_CTRL_CROSS;
    const unsigned fast_ms=200;
    int fast=0, stop_on_pen=0;
    runtime_console_line("Monday map: starting errand dialogue");
    for(unsigned i=0;i<sizeof(cues)/sizeof(*cues);i++){
        const int mark=cues[i].mark;
        const int draw=mark!=writing33 && mark!=6;
        unsigned duration=!fast&&sound_on&&volume27?audio_map27(cues[i].key):0;
        if(!duration)duration=cues[i].fallback_ms;
        uint64_t start=sceKernelGetProcessTimeWide();
        // On the first location the Dude recalls his workplace before marking it.
        const unsigned wait=!fast&&i==2?500:0;
        const unsigned ink_ms=fast?fast_ms:(mark%2?560:840);
        const unsigned fast_hold=draw&&(mark%2)?fast_ms:0;
        uint64_t fast_deadline=fast?start+1000*(draw?fast_ms+fast_hold:0):0;
        int began=0;
        for(;;){
            uint64_t ms=(sceKernelGetProcessTimeWide()-start)/1000;
            if(ms>=wait){
                if(!began&&draw&&sound_on&&volume27){
                    // PC switches the next writing sound to the voice slot.
                    if(stop_on_pen){audio_map_stop27();stop_on_pen=0;}
                    audio_check33();
                }
                began=1;writing33=mark;
                portion33=draw?clamp((float)(ms-wait)/ink_ms,0,1):1;
            }
            world21();
            sceDisplayWaitVblankStart();
            if(sceCtrlPeekBufferPositive(0,&pad,1)>0){
                uint32_t hit=pad.buttons&~was;was=pad.buttons;
                if(!fast&&(hit&accelerate)){
                    // PC MapScreen uses QuickUseMap to shorten all remaining stages.
                    fast=1;
                    fast_deadline=sceKernelGetProcessTimeWide()+1000*(fast_ms+fast_hold);
                    stop_on_pen=sound_on&&volume27;
                    runtime_console_line("Monday map: fast reveal");
                }
            }
            if(fast){
                if(sceKernelGetProcessTimeWide()<fast_deadline)continue;
                // Finish this mark before moving on. Each later cue is still rendered.
                writing33=mark;
                portion33=1.f;
                world21();
                sceDisplayWaitVblankStart();
                break;
            }
            if(ms>=duration+90 && (!draw||portion33>=1))break;
        }
    }
    audio_music34(0);audio_map_stop27();audio_pause(!sound_on);
    writing33=-1;
    for(int i=0;i<45&&(pad.buttons&accelerate);i++){
        sceDisplayWaitVblankStart();sceCtrlPeekBufferPositive(0,&pad,1);
    }
    button_state21=pad.buttons;previous=started=sceKernelGetProcessTimeWide();frames=0;
    runtime_console_line("Monday map: dialogue closed");
}
void scene_monday33(void){
    if(!intro27)return;
    intro27=0;
    if(hud22.pending==2)hud22.pending=0;
    pad28_reset();panel_open=0;
    intro_map27();
}

