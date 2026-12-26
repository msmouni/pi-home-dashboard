let chartsReady = false;

google.charts.load("current", { packages: ["corechart"] });
google.charts.setOnLoadCallback(initialize);

function initialize() {
    chartsReady = true;
    fetchAll();
    setInterval(fetchAll, 5000); // update every 5s
}

// Data of the sensors tab
function fetchAll() {
    if (!chartsReady || activeTab !== "sensors") {
        return;
    }

    fetchSensorData();
    fetchExternalWeather();
    fetchZigbeeDevices();
    fetchPermitJoin();
}
