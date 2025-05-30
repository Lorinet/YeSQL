import 'dart:convert';

import '../data/data.dart';

class DataInterop {
  static Data decodeRows(String js) {
    Map<String, dynamic> json = jsonDecode(js);
    return Data.fromJson(json);
  }

  static Data decodeTestRows() {
    return decodeRows("""{"\\u0007":[{"\\u0007":[{"\\u0006":{"name":"Screws.id","data":{"\\u0002":null},"attributes":{"key":true,"nullable":false,"unique":false,"autoincrement":true,"reference":null,"default":{"\\u0002":0}}}},{"\\u0006":{"name":"Screws.name","data":{"\\u0001":null},"attributes":{"key":false,"nullable":false,"unique":true,"autoincrement":false,"reference":null,"default":null}}},{"\\u0006":{"name":"Screws.manufacturer","data":{"\\u0002":null},"attributes":{"key":false,"nullable":false,"unique":false,"autoincrement":false,"reference":["Manufacturers",1],"default":null}}},{"\\u0006":{"name":"Screws.price","data":{"\\u0003":null},"attributes":{"key":false,"nullable":false,"unique":false,"autoincrement":false,"reference":null,"default":null}}}]},{"\\u0007":[{"\\u0002":0},{"\\u0001":"Simple screw"},{"\\u0002":0},{"\\u0003":0.2}]},{"\\u0007":[{"\\u0002":1},{"\\u0001":"Fancy screw"},{"\\u0002":0},{"\\u0003":0.45}]},{"\\u0007":[{"\\u0002":2},{"\\u0001":"Golden series airplane impeller structural shaft suspension rack reinforcement steel bar attachment screw"},{"\\u0002":0},{"\\u0003":6.45}]},{"\\u0007":[{"\\u0002":3},{"\\u0001":"Torxx screw, 24mm"},{"\\u0002":1},{"\\u0003":0.3}]},{"\\u0007":[{"\\u0002":4},{"\\u0001":"Expensive ass screw"},{"\\u0002":1},{"\\u0003":2.3}]},{"\\u0007":[{"\\u0002":5},{"\\u0001":"Car screw"},{"\\u0002":1},{"\\u0003":0.82}]},{"\\u0007":[{"\\u0002":6},{"\\u0001":"Bicycle wheel screw"},{"\\u0002":1},{"\\u0003":0.57}]},{"\\u0007":[{"\\u0002":7},{"\\u0001":"Cheap screw"},{"\\u0002":2},{"\\u0003":0.05}]},{"\\u0007":[{"\\u0002":8},{"\\u0001":"Wooden screw"},{"\\u0002":2},{"\\u0003":0.09}]}]}""");
  }
}
