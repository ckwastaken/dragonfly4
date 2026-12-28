function updateClocks() {
  const now = new Date();
  const second = now.getSeconds();
  const minute = now.getMinutes();
  const hour = now.getHours();
  const secondDeg = second * 6;
  const minuteDeg = minute * 6 + second * 0.1;
  const hourDeg = (hour % 12) * 30 + minute * 0.5;
  document.getElementById("second").style.transform =
    `rotate(${secondDeg - 90}deg)`;
  document.getElementById("minute").style.transform =
    `rotate(${minuteDeg - 90}deg)`;
  document.getElementById("hour").style.transform =
    `rotate(${hourDeg - 90}deg)`;
  const formatted = now.toLocaleTimeString();
  document.getElementById("digitalTime").textContent = formatted;
}
setInterval(updateClocks, 1000);
updateClocks();
function showTab(tab) {
  document
    .querySelectorAll(".tab")
    .forEach((t) => t.classList.remove("active"));
  document
    .querySelectorAll(".tab-content")
    .forEach((c) => c.classList.remove("active"));
  document
    .querySelector(`.tab[onclick="showTab('${tab}')"]`)
    .classList.add("active");
  document.getElementById(tab).classList.add("active");
}
