// What the core and the computer say, as the page shows it.

/** A reason can stand after a colon, so it starts with a small letter. This is for where it stands alone. */
export const alone = (why: string) => why.charAt(0).toUpperCase() + why.slice(1);
