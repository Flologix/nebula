/** Nebula's logo, a ringed planet (public/nebula.svg, from assets/brand/nebula-mark.svg). */
export function NebulaMark({ size = 56, className }: { size?: number; className?: string }) {
  return <img className={`nebula-mark${className ? ` ${className}` : ""}`} src="/nebula.svg" width={size} height={size} alt="Nebula" />;
}
