// Host bridge for the original Postal2Extras vending Interaction. The script owns
// inventory, prices, caps, purchases, sounds and pause. No invented stock or prices.
use super::{GameVm, ObjectId, RunResult};
use p2_vm::Value;
use p2_script::{StructLayout, Type};

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Row {
    pub(super) price:i32, pub(super) amount:i32, pub(super) stock:i32,
    pub(super) name:[u8;96],
}
impl Default for Row {
    fn default() -> Self { Self {price:0, amount:0, stock:0, name:[0;96]} }
}
#[repr(C)]
pub(super) struct Panel {
    pub(super) active:i32, pub(super) count:i32, pub(super) selected:i32,
    pub(super) money:i32, pub(super) status:i32,
    pub(super) rows:[Row;32], pub description:[u8;256],
    pub(super) icon:[u8;64], pub(super) inventory:i32, pub(super) cola:i32, pub art:[[u8;96];36],
}
impl Default for Panel {
    fn default() -> Self {
        Self {active:0,count:0,selected:0,money:0,status:0,rows:[Row::default();32],description:[0;256],icon:[0;64],inventory:0,cola:0,art:[[0;96];36]}
    }
}

fn current(vm:&GameVm,player:ObjectId)->Option<ObjectId> {
    if !vm.paused(){return None}
    let s=&vm.store;
    let viewport=s.object_of(player,p2_vm::Prop::Player).or_else(||vm.viewport())?;
    s.objects_of(viewport,"LocalInteractions").flatten()
        .find(|&id|s.is_a(id,"P2EVendingMachineInteraction"))
}
fn money(vm:&GameVm,id:ObjectId)->i32 {
    vm.store.object_of(id,"MenuUserMoney").map_or(0,|m|vm.store.float_of(m,"Amount") as i32)
}
fn field<'a>(layout:&'a StructLayout,row:&'a [Value],key:&str)->Option<(&'a Type,&'a Value)>{
    let idx=layout.properties.iter().position(|f| f.name.eq_ignore_ascii_case(key))?;
    Some((&layout.properties[idx].ty,row.get(idx)?))
}
fn number(layout:&StructLayout,row:&[Value],key:&str)->Option<i32>{
    match field(layout,row,key)?.1 {
        Value::Byte(n)=>Some(*n as i32),Value::Int(n)=>Some(*n),_=>None,
    }
}
fn text(out:&mut [u8],layout:&StructLayout,row:&[Value],key:&str){
    out.fill(0);
    if let Some((_,Value::Str(v)))=field(layout,row,key) {
        let mut end=v.len().min(out.len()-1);
        while !v.is_char_boundary(end){end-=1;}
        out[..end].copy_from_slice(&v.as_bytes()[..end]);
    }
}
fn inventory(vm:&mut GameVm,id:ObjectId,pickup:ObjectId,also_ammo:bool)->Option<i32>{
    let class=vm.class_of_object(pickup).ok()??;
    let Value::Object(Some(kind))=vm.store.default_value(class,"InventoryType")? else{return None};
    let owner=vm.store.object_of(id,"MenuUser")?;
    let find=vm.find_object_function(owner,"FindInventoryType").ok()??;
    let item=vm.call(&find,Some(owner),vm.store.object(owner).class?,[Value::Object(Some(kind))]).ok()?;
    let s=&vm.store;
    let Some(Value::Object(Some(item)))=item else{
        let mut parent=Some(class);
        while let Some(c)=parent {
            if !also_ammo && s.name(s.class(c).name).eq_ignore_ascii_case("WeaponPickup"){return Some(-1)}
            parent=s.class(c).super_class;
        }
        return Some(0)
    };
    if s.is_a(item,"Ammunition"){return Some(s.int_of(item,"AmmoAmount"))}
    if s.is_a(item,p2_vm::Kind::P2PowerupInv){return Some(s.float_of(item,"Amount") as i32)}
    s.object_of(item,"AmmoType").map(|ammo|s.int_of(ammo,"AmmoAmount"))
}
fn read(vm:&mut GameVm,id:ObjectId,out:&mut Panel)->Option<()> {
    let s=&vm.store;
    let machine=s.object_of(id,"VMT")?;
    let class=s.object(machine).class?;
    let idx=s.property_index(class,"ItemList")?;
    let Type::Array(inner)=&s.class(class).layout.properties.get(idx)?.ty else{return None};
    let Type::Struct(layout)=inner.as_ref() else{return None};
    let Value::Array(items)=s.property_at(machine,idx)? else{return None};
    out.money=money(vm,id);
    out.count=items.len().min(out.rows.len()) as i32;
    out.selected=out.selected.clamp(0,out.count);
    out.description.fill(0);
    out.icon.fill(0);
    out.inventory=0;
    out.cola=s.is_a(machine,"xCrackolaVendingMachine") as i32;
    for (i,k) in ["Background","ItemButton","ItemBox","MoneyBox"].iter().enumerate(){
        out.art[i].fill(0);
        if let Some(t)=s.object_of(machine,*k){
            let path=s.object(t).path.as_bytes();
            if path.len()<96{out.art[i][..path.len()].copy_from_slice(path);}
        }
    }
    let mut selected=None;
    for (i,(dst,item)) in out.rows.iter_mut().zip(items.iter()).enumerate() {
        let Value::Struct(row)=item else{return None};
        let (Type::Struct(rate),Value::Struct(buy))=field(layout,row,"ItemBuyRate")? else{return None};
        dst.price=number(rate,buy,"ItemPrice")?;
        dst.amount=number(rate,buy,"ItemAmount")?;
        dst.stock=number(layout,row,"QuantityAvailable")?;
        text(&mut dst.name,layout,row,"ItemName");
        text(&mut out.art[4+i],layout,row,"ItemIconName");
        if i==out.selected as usize {
            text(&mut out.description,layout,row,"ItemDescription");
            text(&mut out.icon,layout,row,"ItemIconName");
            if let Some((_,Value::Object(Some(pickup))))=field(layout,row,"ItemPickup") {
                let also_ammo=matches!(field(layout,row,"bWeaponIsAlsoAmmo"),Some((_,Value::Bool(true))));
                selected=Some((*pickup,also_ammo));
            }
        }
    }
    if let Some((pickup,also_ammo))=selected {
        out.inventory=inventory(vm,id,pickup,also_ammo).unwrap_or(0);
    }
    Some(())
}
fn select(vm:&mut GameVm,id:ObjectId,out:&Panel) {
    // PC PostRender sets these fields from the pointer. The Vita uses a row cursor.
    let exit=out.selected==out.count;
    vm.store.set(id,"SelectedItemButton",Value::Int(if exit {-1}else{out.selected}));
    vm.store.set(id,"bExitButtonHighlighted",Value::Bool(exit));
}
pub(super) fn update(vm:&mut GameVm,player:ObjectId,action:i32,out:&mut Panel)->RunResult<bool>{
    if vm.paused() {
        let wish={
            let st=&vm.store;
            st.object_of(player,p2_vm::Prop::Player).or_else(||vm.viewport()).and_then(|viewport|
                st.objects_of(viewport,"LocalInteractions").flatten()
                    .find(|&id|!st.is_deleted(id)&&st.is_a(id,"LeprechaunGaryInteraction")))
        };
        if let Some(id)=wish {
            if out.active!=2 {
                out.active=2;out.count=5;out.selected=5;out.status=0;
                report_line!("WISH85 open");
                return Ok(true)
            }
            match action {
                1|5=>out.selected=(out.selected+4)%5,
                2|6=>out.selected=if out.selected==5 {0}else{(out.selected+1)%5},
                16..=21=>out.selected=action-16, // hover, including empty space
                3 if out.selected==5=>out.selected=0,
                3|4|32..=36=>{
                    let choice=match action {4=>4,32..=36=>action-32,_=>out.selected};
                    vm.store.set(id,"HighlightedButton",Value::Int(choice));
                    vm.event(id,"LeftClick",[])?;
                    out.active=0;
                    report_line!("WISH85 choice={choice} paused={}",vm.paused());
                    return Ok(false)
                },
                _=>{}
            }
            return Ok(true)
        }
    }
    if out.active==2 {out.active=0;out.status=0;}
    let Some(id)=current(vm,player) else{out.active=0;out.status=0;return Ok(false)};
    let opening=out.active==0;
    if opening {
        out.selected=0;
        out.status=0;
        if read(vm,id,out).is_none(){
            vm.event(id,"execBackButton",[])?;
            return Ok(false);
        }
        out.active=1;
        select(vm,id,out);
    }
    // Never let the edge which opened the panel also buy the first item.
    if opening || action==0 {return Ok(true)}
    if action==4 || (action==3 && out.selected==out.count) {
        vm.event(id,"execBackButton",[])?;
        out.active=0;out.status=0;
        return Ok(false);
    }
    if action==3 {
        select(vm,id,out);
        let before=money(vm,id);
        vm.event(id,"execConfirmButton",[])?;
        out.status=if money(vm,id)<before {1}else{2};
    } else {
        let step=match action {1=>-1,2=>1,5=>-8,6=>8,_=>return Ok(true)};
        out.selected=(out.selected+step).clamp(0,out.count);
        out.status=0;
    }
    if read(vm,id,out).is_none() {
        vm.event(id,"execBackButton",[])?;
        out.active=0;
        return Ok(false)
    }
    select(vm,id,out);
    Ok(true)
}

