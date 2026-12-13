/** The Today heading in Turkish: the greeting follows the hour the test runs at. */
export const todayHeading = (name: string) => new RegExp(`^(Günaydın|İyi günler|İyi akşamlar), ${name}$`);
