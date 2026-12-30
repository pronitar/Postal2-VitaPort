// PL-Intro can dispatch its peer travel without SendPlayerToFirstDay.
// Restore only the pending first-day marker. Original PostTravel handles
// game-state initialization, then the normal PlayerPrepSave checks apply.
use super::{Session,TravelUrl,Value};

pub(super) fn prepare(s:&mut Session,url:&TravelUrl) {
    if s.campaign!=3 || !s.map.eq_ignore_ascii_case("pl-intro")
        || !url.map.eq_ignore_ascii_case("PL-Highlands")
        || !url.portal.eq_ignore_ascii_case("PlayerStart")
        || !url.options.iter().any(|o|o.eq_ignore_ascii_case("peer"))
    {return}
    let Some(gs)=s.travel_state() else{return};
    let st=&mut s.vm.store;
    if st.is_deleted(gs) || !st.flag_of(gs,"bPreGameMode")
        || st.flag_of(gs,"bChangeDayPostTravel") || st.int_of(gs,"CurrentDay")!=0
        || st.int_of(gs,"NextDay")!=0
    {return}
    st.set(gs,"bChangeDayPostTravel",Value::Bool(true));
}
