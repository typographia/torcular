import { mount, View, WebView } from "nsh";

function App() {
  return (
    <View style={{ flex: 1, backgroundColor: "#ffffff" }}>
      <WebView src="http://127.0.0.1:8000/?file=/sample.pdf" style={{ flex: 1 }} />
    </View>
  );
}

mount(App);
