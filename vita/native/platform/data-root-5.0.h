#ifndef POSTAL_DATA_341
#define POSTAL_DATA_341
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <errno.h>
#define ROOT341_OLD "ux0:data/postal2-vita"
#define ROOT52 "ux0:data/POSTAL2Complete"
#define ROOT341_ALT "ux0:postal2-vita"
const char *game_path341(void);
const char *log_path341(void); const char *root500(void);
FILE *data_open341(const char *path,const char *mode);
int data_remove341(const char *path);
int data_rename341(const char *from,const char *to);
#ifdef DATA_ROOT_IMPLEMENTATION341
#define BOOT_IMPLEMENTATION51
#endif
#include "boot-5.1.h"
#ifdef DATA_ROOT_IMPLEMENTATION341
#include "view-format-4.16b.h"
static const char *selected341;
static int retail422;
int retail_root422(void){return retail422;}
static char selected_game341[128],selected_log341[128];
static char why341[2][136];
const char *game_path341(void){return selected_game341;}
const char *log_path341(void){return selected_log341;}
#include <psp2/io/stat.h>
static int classic51,skipclassic51;
const char *root500(void){return classic51?ROOT341_OLD "/Classic1337":selected341;}
static int root_valid341(const char *root,char *why){
    /* Only locate the data directory before the first swap. */
    char marker[160];SceIoStat st={0};
    snprintf(marker,sizeof marker,"%s/System/Postal2Game.u",root);
    retail422=sceIoGetstat(marker,&st)>=0&&st.st_size>0;
    if(!strcmp(root,ROOT341_OLD)&&!skipclassic51){
        classic51=sceIoGetstat(ROOT341_OLD "/Classic1337/System/Engine.u",&st)>=0||
            sceIoGetstat(ROOT341_OLD "/Classic1337/System/Postal2.u",&st)>=0;
        retail422|=classic51;
    }
    else classic51=0;
    if(!retail422)snprintf(why,136,"Missing System/Postal2Game.u");
    if(!retail422)return 0;

    why[0]=0;return 1;
}
static int select_root341(const char *primary,const char *other){
    if(selected341)return 1;
    const char *roots[3]={ROOT52,primary,other};
    for(int i=0;i<3;i++)if(root_valid341(roots[i],why341[i?1:0])){
        if((unsigned)snprintf(selected_game341,sizeof selected_game341,"%s/game",classic51?ROOT341_OLD "/Classic1337":roots[i])>=sizeof selected_game341||
           (unsigned)snprintf(selected_log341,sizeof selected_log341,"%s/errors-public.log",roots[i])>=sizeof selected_log341)return 0;
        selected341=roots[i];return 1;
    }
    return 0;
}
static const char *resolve341(const char *p,char *out,size_t cap){
    const size_t n=sizeof(ROOT341_OLD)-1;
    if(strncmp(p,ROOT341_OLD,n)||(p[n]&&p[n]!='/'))return p;
    if(!selected341){errno=ENOENT;return NULL;}
    if((unsigned)snprintf(out,cap,"%s%s",(!strncmp(p+n,"/game/",6)||!strcmp(p+n,"/game")||!strncmp(p+n,"/settings",9)||!strncmp(p+n,"/menuchoice",11))?root500():selected341,p+n)>=cap){errno=ENAMETOOLONG;return NULL;}
    return out;
}
FILE *data_open341(const char *path,const char *mode){
    char local[256];
    if(retail422&&selected341&&!strcmp(mode,"rb")){
        // The legacy campaign selector calls exists27 through this read-only API.
        if(!strcmp(path,ROOT341_OLD "/game/PL/System/PLGame.u")){
            if(!boot_available51(3)){errno=ENOENT;return NULL;}
            snprintf(local,sizeof local,"%s/Paradise Lost/System/PLGame.u",selected341);
            return fopen(local,mode);
        }
        static const char *const movie[][2]={{"intro.roq","intro.RoQ"},{"pigeons.roq","pigeons.RoQ"},{"outro.roq","outro.RoQ"}};
        static const char prefix[]=ROOT341_OLD "/story30/";
        if(!strncmp(path,prefix,sizeof prefix-1)){
            for(unsigned i=0;i<3;i++)if(!strcmp(path+sizeof prefix-1,movie[i][0])){
                snprintf(local,sizeof local,"%s/Movies/%s",root500(),movie[i][1]);
                FILE *f=fopen(local,mode);if(f)return f;
                break;
            }
        }
    }
    const char *p=resolve341(path,local,sizeof local);
    FILE *f=p?fopen(p,mode):NULL;
    if(!f&&selected341&&!strcmp(selected341,ROOT52)&&!strcmp(mode,"rb")){
        static const char *const shared[]={"fancy27.bin","help34.bin","uiart34.bin","visual48.bin","scope414.bin","nip416.bin","loading219.bin","loading413.bin"};
        for(unsigned i=0;i<sizeof shared/sizeof *shared;i++){
            snprintf(local,sizeof local,"%s/%s",ROOT341_OLD,shared[i]);
            if(!strcmp(path,local))return fopen(local,mode);
        }
    }
    return f;
}
int data_remove341(const char *path){
    char local[256];const char *p=resolve341(path,local,sizeof local);return p?remove(p):-1;
}
int data_rename341(const char *from,const char *to){
    char a[256],b[256];const char *p=resolve341(from,a,sizeof a),*q=resolve341(to,b,sizeof b);
    return p&&q?rename(p,q):-1;
}
#endif
#endif
