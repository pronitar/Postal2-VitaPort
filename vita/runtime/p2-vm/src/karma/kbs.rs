use super::*;

pub(super) struct Link {
    pub(super) endpoints: (BodyId, Option<BodyId>),
    joint: p2_physics::BallJoint,
}

impl<L: LoaderRef> Vm<L> {
    pub(super) fn kbs_tick(&mut self) {
        let Some(world) = &mut self.karma.world else { return };
        let bodies = &self.karma.bodies;
        let endpoints = |j| {
            let first = self.store.object_of(j, "KConstraintActor1")?;
            let a = bodies.get(&first)?.id;
            let b = match self.store.object_of(j, "KConstraintActor2") {
                Some(other) => Some(bodies.get(&other)?.id),
                None => None,
            };
            Some((a,b))
        };
        let mut obsolete = Vec::new();
        for (&j, link) in &self.karma.joints {
            if self.store.is_deleted(j) || self.store.physics_of(j) != Some(EPhysics::Karma)
                || endpoints(j) != Some(link.endpoints) { obsolete.push(j); }
        }
        for j in obsolete {
            if let Some(link) = self.karma.joints.remove(&j) { world.release_ball_joint(link.joint); }
        }
        self.karma.joint_actors.retain(|&j| !self.store.is_deleted(j) && self.store.physics_of(j) == Some(EPhysics::Karma));
        for &j in &self.karma.joint_actors {
            if self.karma.joints.contains_key(&j) { continue; }
            let Some((a,b)) = endpoints(j) else { continue };
            let joint=if self.store.is_a(j,"KHinge") {
                let v=|p:&str|self.store.vector(j,p);
                world.door_hinge411(a,v("KPos1")*50.0,self.store.vector(j,Prop::Location),
                    v("KPriAxis1"),v("KSecAxis1"),v("KPriAxis2"),v("KSecAxis2"))
            }else{
                world.ball_joint(a,b,self.store.vector(j,Prop::Location))
            };
            if let Some(joint) = joint {
                self.karma.joints.insert(j, Link { endpoints: (a,b), joint });
            }
        }
        if self.karma.joints.is_empty() { return; }
        // Pawns are swept by the VM outside Rapier. Apply their weight once per supported body.
        let mut loaded = FxHashSet::default();
        for link in self.karma.joints.values() {
            for id in [Some(link.endpoints.0),link.endpoints.1].into_iter().flatten() {
                if !loaded.insert(id) { continue; }
                let Some(&base) = self.karma.actors.get(&id) else { continue };
                let Some(Value::Array(attached)) = self.store.get(base, Prop::Attached) else { continue };
                for value in attached {
                    let Value::Object(Some(o)) = value else { continue };
                    if self.store.is_deleted(o) || self.store.physics_of(o) != Some(EPhysics::Walking)
                        || !self.store.is_a(o, crate::Kind::Pawn) || self.store.object_of(o,Prop::Base) != Some(base) { continue; }
                    // Unreal pawn mass and KMass use different scales. Approximate
                    // a standard 100-unit pawn as a quarter of one section.
                    let ratio = (self.store.float_of(o,Prop::Mass) / 400.0).clamp(0.0, 1.0);
                    if !ratio.is_finite() || ratio == 0.0 { continue; }
                    let mass = world.mass(id).unwrap_or_default();
                    let point = self.store.vector(o, Prop::Location);
                    if mass.is_finite() && mass > 0.0 && point.size().is_finite() {
                        world.add_force(id, world.gravity() * (mass * ratio), Some(point));
                    }
                }
            }
        }
    }
}



