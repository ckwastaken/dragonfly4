// Grab DOM elements
const display = document.getElementById("display");
const startBtn = document.getElementById("startBtn");
const stopBtn = document.getElementById("stopBtn");
stopBtn.disabled = true;

const resetBtn = document.getElementById("resetBtn");

// State variables
let startTime = 0;
let elapsedTime = 0;
let timerInterval = null;

// Formats milliseconds into HH:MM:SS.mm
function formatTime(ms) {
  let totalSeconds = Math.floor(ms / 1000);
  let totalMinutes = Math.floor(totalSeconds / 60);
  let hours = Math.floor(totalMinutes / 60);

  let displayMs = Math.floor((ms % 1000) / 10); // Extract 2-digit milliseconds
  let displaySecs = totalSeconds % 60;
  let displayMins = totalMinutes % 60;
  let displayHours = hours;

  // Pad single digits with leading zeros
  let hrsStr = String(displayHours);
  let minStr = String(displayMins).padStart(2, "0");
  let secStr = String(displaySecs).padStart(2, "0");
  let msStr = String(displayMs).padStart(2, "0");

  if (hrsStr == "0") {
    return `${minStr}:${secStr}.${msStr}`;
  }
  return `${hrsStr}:${minStr}:${secStr}.${msStr}`;
}

// Start tracking time
startBtn.addEventListener("click", () => {
  if (!timerInterval) {
    startBtn.disabled = true;
    stopBtn.disabled = false;
    // Offset start time by already elapsed time (important for pause/resume)
    startTime = Date.now() - elapsedTime;

    timerInterval = setInterval(() => {
      elapsedTime = Date.now() - startTime;
      display.textContent = formatTime(elapsedTime);
    }, 10); // Update roughly every 10 milliseconds
  }
});

// Stop tracking time
stopBtn.addEventListener("click", () => {
  clearInterval(timerInterval);
  startBtn.disabled = false;
  stopBtn.disabled = true;
  timerInterval = null; // Reset interval variable so it can be restarted
});

// Reset stopwatch back to zero
resetBtn.addEventListener("click", () => {
  clearInterval(timerInterval);
  timerInterval = null;
  elapsedTime = 0;
  startTime = 0;
  display.textContent = "00:00.00";
});

display.textContent = "00:00.00";
