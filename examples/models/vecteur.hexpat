#pragma filename *.hfv
#pragma description Longueur du vecteur et angle avec l’axe horizontal
le float x @ 0;
le float y @ $;
fn norme(double a, double b) {
    return builtin::std::math::sqrt(a * a + b * b);
};
double longueur = norme(x, y);
double angle = builtin::std::math::atan2(y, x);
builtin::std::print("Longueur {:.3f} mm", longueur);
builtin::std::print("Angle {:.4f} rad", angle);
