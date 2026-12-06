export function build(schemes: Iterable<[string, string]>, house?: { slug: string; title: string; tone: "dark" | "light"; css: string }[]): { files: Map<string, string>; problems: string[] };
export function popular(): [string, string][];
export function builtIn(): string;
export function houseThemes(): { slug: string; title: string; tone: "dark" | "light"; css: string }[];
