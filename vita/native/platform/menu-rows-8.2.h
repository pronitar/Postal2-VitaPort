/* Build the same rows for navigation and painting. The capacity includes Back.
   Only the options list needs room for the two profile-dependent entries. */
enum { MENU_PAGE47=9, MENU_OPTIONS79C=10 };
typedef struct {
    int first,total,capacity;
    const char *label[MENU_OPTIONS79C];
    char value[MENU_OPTIONS79C][52];
} MenuRows47;

static MenuRows47 menu_rows79c(int scr,int sel){
    int capacity=scr==SETUP21?MENU_OPTIONS79C:MENU_PAGE47;
    return (MenuRows47){.first=sel>0?sel/capacity*capacity:0,.capacity=capacity};
}
static void menu_add47(MenuRows47 *rows,const char *label){
    int i=rows->total++-rows->first;
    if((unsigned)i<(unsigned)rows->capacity)rows->label[i]=label;
}
static void menu_value47(MenuRows47 *rows,const char *s){
    int i=rows->total-rows->first-1;
    if((unsigned)i<(unsigned)rows->capacity)snprintf(rows->value[i],sizeof rows->value[i],"%s",s);
}
static int menu_visible47(const MenuRows47 *rows){
    int n=rows->total-rows->first;
    return n>rows->capacity?rows->capacity:n>0?n:0;
}

