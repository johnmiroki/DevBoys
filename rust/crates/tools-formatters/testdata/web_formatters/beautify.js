// greet people
function greet(name, greeting) {
  const message = greeting + ", " + name + "!";   console.log(message); return message;
}
const people = ['Ada', "Linus"];
for (const p of people) greet(p, 'Hello')
const point = {x: 1, y: 2, label: `p ${1 + 1}`};
class Shape { constructor(sides) { this.sides = sides } area() { return 0 } }
export default async function load(url) { const response = await fetch(url); return response.json() }
