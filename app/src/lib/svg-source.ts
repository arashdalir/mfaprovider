/** An image address for SVG markup, so it is drawn as a picture and never run as markup. */
export const svgSource = (svg: string) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
