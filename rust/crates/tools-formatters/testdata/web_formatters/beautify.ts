interface User { id: number; name?: string }
type Pair<T> = [T, T];
function first<T>(items: T[]): T | undefined { return items[0] }
enum Color { Red, Green = "green" }
const user: User = {id: 1}
