/** Splits a checked theme colour into what a colour field can show, and the opacity it cannot. */
export function splitColor(color: string): { solid: string; alpha: string } {
  const hex = color.length === 4 ? [...color.slice(1)].map((digit) => digit + digit).join("") : color.slice(1);
  return { solid: `#${hex.slice(0, 6)}`.toLowerCase(), alpha: hex.slice(6) };
}

function luminance(color: string): number {
  const { solid } = splitColor(color);
  const [r, g, b] = [1, 3, 5]
    .map((at) => Number.parseInt(solid.slice(at, at + 2), 16) / 255)
    .map((part) => (part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
}

/** How well one colour can be read on another, from 1 to 21, as WCAG defines it. */
export function contrast(a: string, b: string): number {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light! + 0.05) / (dark! + 0.05);
}
