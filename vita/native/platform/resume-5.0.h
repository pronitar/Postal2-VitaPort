/* Poll at input boundaries, outside GPU submission and outside the mixer.
   Do not rely on an audio driver failure for detecting a sleep cycle. */
static int resume_pending42, inactive42, quit42;
static unsigned attempts42, wait42;
static int resume_vm48, view_ready48;
int take_resume48(void){int flag=resume_vm48;resume_vm48=0;return flag;}
extern int p2_audio_ready48(void);
extern void audio_reopen42(void);
extern void runtime_console_resume42(void);
extern void p2_audio_resume42(void);
extern uint32_t audio_reopen_failures42(void);


static int reopen_view42(void){
    // No persistent file handle. Refill the GPU bank from the in-memory mesh.
    view_refresh55();return 1;
}
static int resume_poll42(void){
    SceAppMgrSystemEvent ev;
    int wake=0;
    for(int i=0;i<8;i++){
        memset(&ev,0,sizeof ev);
        if(sceAppMgrReceiveSystemEvent(&ev)<0 || !ev.systemEvent)break;
        switch(ev.systemEvent){
            case SCE_APPMGR_SYSTEMEVENT_ON_DEACTIVATE: inactive42=1;break;
            case SCE_APPMGR_SYSTEMEVENT_ON_RESUME: wake=1;inactive42=0;break;
            case SCE_APPMGR_SYSTEMEVENT_ON_ACTIVATE: if(inactive42)wake=1;inactive42=0;break;
            case SCE_APPMGR_SYSTEMEVENT_REQUEST_QUIT: quit42=1;break;
        }
    }
    if(quit42){scene_cancel49();return 1;}
    if(inactive42||wake)scene_cancel49();
    if(wake){
        pad28_reset();
        resume_vm48=1;view_ready48=0;
        resume_pending42=1;wait42=attempts42=0;
        runtime_console_resume42();
        p2_audio_resume42();
    }
    if(resume_pending42){
        if(wait42){wait42--;return 0;}
        unsigned failed=audio_reopen_failures42();
        int ready=p2_audio_ready48();
        if(!view_ready48)view_ready48=reopen_view42();
        if(view_ready48)resume_vm48=1;
        char line[115];
        snprintf(line,sizeof line,"RESUME48 attempt=%u view=%d audio_output=%d bank_errors=%u",attempts42+1,view_ready48,ready,failed);
        runtime_console_line(line);
        // Require an actual successful output after opening the new port.
        // Retry file handles independently so delayed storage cannot churn the port.
        if(ready>0 && failed)audio_reopen42();
        attempts42++;
        if((attempts42>=2 && view_ready48 && (ready<0 || (ready>0 && !failed))) || attempts42>=12)resume_pending42=0;
        wait42=attempts42<6?20:90;
    }
    return 0;
}
