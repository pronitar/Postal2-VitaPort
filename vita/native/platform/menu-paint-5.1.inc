    if(menu_tail47(scr))menu_add47(&rows,L27("Назад","Back"));
    const int count=menu_visible47(&rows);
    const char **labels=rows.label;
    char (*values)[52]=rows.value;
    sel-=rows.first;
    if(scr==SAVES22){
        load_menu413(live,sel,title,labels[count-1]);
        finish21(1);
        return rows.total;
    }
    const int pick=scr==PICK27;
    const int pause=scr==PAUSE21,slots=scr==WRITE27;
    const int compact=pick||scr==SETUP21||pause;

    int step=option_step012(count);
    int y0=slots?38+(6-count)*30:pick?92:option_top012(count,step);
    int x0=slots?154:pick?187:compact?278:188;
    int span=960-x0*2;
    int centered=scr==ERASE41||slots||scr==EXIT21||scr==OVERWRITE27||scr==RESET27;
    menu_begin47(live,compact?1:2,centered?-1:x0,y0+20,span+(centered?62:0),pause&&logo21?NULL:title);
    if(rows.total>rows.capacity){
        char page[32];
        snprintf(page,sizeof page,"%d / %d",1+rows.first/rows.capacity,1+(rows.total-1)/rows.capacity);
        menu_text418(913,26,MENU_HINT47,115,1,MENU_TEXT_META,page);
    }
    if(pause&&logo21)vita2d_draw_texture_scale(logo21,365,y0+3,230.f/1024,230.f/1024);
    for(int i=0;i<count;i++){
        int y=y0+75+i*step;
        if(pick){
            y=y0+75+i*47;
            if(i<4){mode_row53(i,y,i==sel,0);continue;}
            if(i==4&&i<count-1){mode_label71b(y,i==sel,labels[i]);continue;}
        }
        if(slots){
            y=y0+79+66*i;
            if(i==count-1)menu_row47(x0,y,span,i==sel,labels[i],NULL);
            else menu_slot47(x0,y,span,i==sel,labels[i],i);
            continue;
        }
        Slider012 v=slider_for012(scr,i+rows.first);
        if(v.value){
            slider_draw012(scr,x0,y,i==sel,labels[i],v);
            continue;
        }
        if(values[i][0]){
            int toggle=!strcmp(values[i],switch27(0))||!strcmp(values[i],switch27(1));
            if(!toggle){menu_row47(x0,y,span,i==sel,labels[i],values[i]);continue;}
            /* TA_Custom: reserve the same control area as the PC menu class. */
            int dx=slider_axis012(scr).x-x0;
            shell_row212(x0,y,24,dx-8,i==sel,labels[i]);
            checkbox91(x0+dx,y+11,!strcmp(values[i],switch27(1)),0);
        }else if(!pick)menu_row47(x0,y,span,i==sel,labels[i],NULL);
        else shell_row212(x0,y,28,span,i==sel,labels[i]);
    }
    if(scr==SIGHT27&&sight27&&reticles48){
        draw_reticle48(style27,alpha27,439);
    }else if(scr==SIGHT27&&sight27){

        /* The reticle is screen-centred, so preview its exact mask below the rows. */
        const ReticleRect27 *rects=style27==1?reticle27_1:style27==2?reticle27_2:reticle27_3;
        int n=style27==1?COUNT27(reticle27_1):style27==2?COUNT27(reticle27_2):COUNT27(reticle27_3);
        for(int i=0;i<n;i++){
            ReticleRect27 r=rects[i];
            solid(480+r.x,439+r.y,r.w,r.h,((uint32_t)(alpha27*255/100)<<24)|(r.tone==2?0xffffff:0x101010));
        }
    }
    const char *note=why27;
    if(!note&&scr==SETUP21)note=option_help91(option_action91(sel+rows.first,live));
    if(!note&&scr==GAME27)note=game_help91(sel+rows.first);
    if(!note&&scr==VIDEO27&&sel==0)note=L27("Настроить яркость.","Adjust brightness.");
    if(!note&&scr==PERF27&&sel==0)note=PORT91("Показывать частоту кадров в левом верхнем углу.","Show the frame rate in the upper left corner.");
    if(!note&&scr==INPUT27){
        if(sel==0)note=PORT91("Показать раскладку кнопок PS Vita.","View the PS Vita controls.");
        if(sel==1)note=L27("Настроить чувствительность правого стика.","Adjust the right stick sensitivity.");
        if(sel==2)note=L27("Инвертировать направление обзора вверх и вниз.","Invert vertical look.");
    }
    if(!note&&scr==SOUND27){
        if(sel==0)note=L27("Включить звук в игре.","Enable game audio.");
        if(sel==1)note=L27("Настроить общую громкость.","Adjust the master volume.");
        if(sel==2)note=L27("Настроить громкость голосов.","Adjust the voice volume.");
        if(sel==3)note=L27("Настроить громкость звуковых эффектов.","Adjust the sound effects volume.");
        if(sel==4)note=L27("Настроить громкость музыки.","Adjust the music volume.");
        if(sel==5)note=L27("Инвертировать звуковые каналы.","Reverse stereo channels.");
        if(sel==6)note=L27("Показывать субтитры во время игры.","Show subtitles during play.");
    }
    if(!note&&scr==SIGHT27){
        if(sel==0)note=L27("Показывать прицел в игре.","Show the reticle during play.");
        if(sel==1)note=L27("Выбрать тип прицела.","Choose a reticle.");
        if(sel==2)note=L27("Настроить интенсивность прицела.","Adjust the reticle intensity.");
    }
    if(!note&&pick&&sel<4)note=detail28(sel);
    if(!note&&pick&&sel==4&&sel<count-1)note=L27("Пройти обе недели подряд.","Play both weeks in succession.");
    /* ShellMenuCW.AddHelpItem spans the menu and uses the plain hint face. */
    if(note&&!why27&&(scr==SETUP21||scr==GAME27||scr==SIGHT27||scr==VIDEO27||scr==PERF27||scr==INPUT27||scr==SOUND27)){
        int left=scr==SETUP21?224:x0;
        note75b(left,y0+75+count*step,19,960-2*left,0,0xffccccccu,note);
    }else if(slots&&note&&!why27)menu_hint47(493,820,note);
    else menu_notice47(pick?(count>5?464:420):493,pick?540:820,note,why27!=NULL);
    finish21(1);
    return rows.total;
