const SENSOR_CHARTS = [
    { value: "temperature", element: "temp_chart", title: "Temperature (°C)" },
    { value: "pressure", element: "pressure_chart", title: "Pressure (hPa)" },
    { value: "humidity", element: "humidity_chart", title: "Humidity (%)" },
];

function fetchSensors() {
    fetch("/sensors")
        .then((response) => response.json())
        .then((sensors) => SENSOR_CHARTS.forEach((chart) => drawSensorChart(chart, sensors)));
}

// One line per sensor measuring this value
function drawSensorChart({ value, element, title }, sensors) {
    const selected = sensors.filter((sensor) =>
        sensor.history.some((reading) => value in reading.values),
    );

    if (selected.length === 0) {
        document.getElementById(element).innerText = "No data";
        return;
    }

    const data = new google.visualization.DataTable();
    data.addColumn("datetime", "Time");
    selected.forEach((sensor) => {
        data.addColumn("number", sensor.online ? sensor.name : `${sensor.name} (offline)`);
    });

    // Sensors are not read at the same time: each reading has its own row
    selected.forEach((sensor, index) => {
        sensor.history.forEach((reading) => {
            const row = new Array(selected.length + 1).fill(null);
            row[0] = new Date(reading.ts);
            row[index + 1] = reading.values[value] ?? null;
            data.addRow(row);
        });
    });
    data.sort(0);

    drawChart(data, element, title);
}

function drawChart(data, elementId, vAxisTitle) {
    const options = {
        interpolateNulls: true,
        legend: { position: "bottom", textStyle: { color: "#d1d5db" } },
        vAxis: {
            title: vAxisTitle,
            textStyle: { color: "#d1d5db" },
            titleTextStyle: { color: "#d1d5db" },
        },
        hAxis: { textStyle: { color: "#d1d5db" } },
        backgroundColor: "#1f2937", // dark background
        titleTextStyle: { color: "#e5e7eb" },

        // Tooltip style
        tooltip: {
            textStyle: { color: "#111827" }, // Tailwind gray-900 (dark text)
            showColorCode: true,
            isHtml: true,
        },
    };
    const chart = new google.visualization.LineChart(
        document.getElementById(elementId),
    );
    chart.draw(data, options);
}
