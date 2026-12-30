use super::*;

pub struct BallJoint {
    joint: ImpulseJointHandle,
    world_anchor: Option<BodyId>,
}

impl World {
    pub fn ball_joint(&mut self, a: BodyId, b: Option<BodyId>, at: p2_math::Vector) -> Option<BallJoint> {
        let p = to_rapier(at);
        if !p.is_finite() || Some(a) == b { return None; }
        let local = |id: BodyId| self.bodies.get(id.0).map(|body| body.position().inverse_transform_point(p));
        let pa = local(a)?;
        let pb = match b { Some(id) => local(id)?, None => Vector::ZERO };
        if !pa.is_finite() || !pb.is_finite() || pa.length_squared().max(pb.length_squared()) > 1.0e10 { return None; }
        for id in [Some(a), b].into_iter().flatten() {
            if self.dormant.contains(&id.0) { self.wake(id); }
            let body = self.bodies.get_mut(id.0)?;

            // A missing cooked mesh falls back to a 1-unit box. Long lever arms on
            // that inertia destabilize joint chains. Bound inertia using the
            // support radius of this endpoint without changing collision or mass.
            let r2 = if id == a { pa } else { pb }.length_squared();
            let floor = (r2 * body.mass() / 6.0).min(1.0e9);
            let current = body.mass_properties().local_mprops.principal_inertia();
            if current.min_element() < floor * 0.99 {
                body.set_additional_mass_properties(MassProperties::new(Vector::ZERO,0.0,Vector::splat(floor)),true);
                body.recompute_mass_properties_from_colliders(&self.colliders);
            }
            body.set_additional_solver_iterations(2);
            body.set_angular_damping(body.angular_damping().max(2.0));
        }
        let anchor = b.unwrap_or_else(|| BodyId(self.bodies.insert(RigidBodyBuilder::fixed().translation(p).build())));
        let constraint = GenericJointBuilder::new(JointAxesMask::LIN_AXES)
            .local_anchor1(pa).local_anchor2(pb).contacts_enabled(false).build();
        let joint = self.impulse_joints.insert(a.0, anchor.0, constraint, true);
        Some(BallJoint { joint, world_anchor: b.is_none().then_some(anchor) })
    }

    // Karma uses 50 Unreal units per metre. Recreate the authored hinge
    // instead of deriving its anchor from a fallen door in a previous save.
    pub fn door_hinge411(&mut self,a:BodyId,local:p2_math::Vector,at:p2_math::Vector,
        pri1:p2_math::Vector,sec1:p2_math::Vector,pri2:p2_math::Vector,sec2:p2_math::Vector)->Option<BallJoint>{
        let frame=|p:p2_math::Vector,s:p2_math::Vector|{
            let x=to_rapier(p).try_normalize()?;
            let y=to_rapier(s);
            let y=(y-x*x.dot(y)).try_normalize()?;
            Some(Rotation::from_mat3(&Mat3::from_cols(x,y,x.cross(y))))
        };
        let (r1,r2)=(frame(pri1,sec1)?,frame(pri2,sec2)?);
        let (p,q)=(to_rapier(local),to_rapier(at));
        if !p.is_finite() || !q.is_finite() || p.length_squared()>1024.*1024.{return None;}
        let current=*self.bodies.get(a.0)?.position();
        let resting68=self.dormant.contains(&a.0);
        // Retain a valid saved swing angle. Only restore the rest transform
        // if the door has separated from its original pin or tipped.
        if (current.transform_point(p)-q).length_squared()>4.0 ||
            (current.rotation*r1*Vector::X).dot(r2*Vector::X)<0.999 {
            let rot=r2*r1.inverse();
            self.set_pose(a,from_rapier(q-rot*p),rot.to_array());
            self.set_velocity(a,[0.;3].into());
            self.set_spin(a,[0.;3].into());
        }
        let body=self.bodies.get_mut(a.0)?;
        body.set_additional_solver_iterations(2);
        body.set_angular_damping(body.angular_damping().max(4.0));
        let anchor=BodyId(self.bodies.insert(RigidBodyBuilder::fixed().translation(q).build()));
        let locked=JointAxesMask::LIN_AXES|JointAxesMask::ANG_Y|JointAxesMask::ANG_Z;
        let joint=GenericJointBuilder::new(locked).local_frame1(Pose::from_parts(p,r1))
            .local_frame2(Pose::from_parts(Vector::ZERO,r2)).contacts_enabled(false).build();
        let joint=self.impulse_joints.insert(a.0,anchor.0,joint,!resting68);
        Some(BallJoint{joint,world_anchor:Some(anchor)})
    }

    pub fn release_ball_joint(&mut self, link: BallJoint) {
        self.impulse_joints.remove(link.joint, true);
        if let Some(id) = link.world_anchor { self.remove_body(id); }
    }
}




