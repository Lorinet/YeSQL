import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../data/data.dart';
import '../riverpods/server_provider.dart';

class DataInterop {
  static Data decodeData(String js) {
    Map<String, dynamic> json = jsonDecode(js);
    return Data.fromJson(json);
  }

  static (List<Signature>, List<List<Data>>) decodeRows(Data data) {
    if (data.datatype != DataType.list) {
      throw Exception(data.data.toString());
    }
    List<Data> rawRows = data.data as List<Data>;
    List<Signature> header = [];
    List<List<Data>> rows = [];
    for (int i = 0; i < rawRows.length; i++) {
      if (i == 0) {
        Data raw = rawRows[i];
        if (raw.datatype != DataType.list) {
          throw new Exception("Invalid signature row: " + raw.toString());
        }
        for (Data cell in raw.data as List<Data>) {
          if (cell.datatype != DataType.signature) {
            throw new Exception("Invalid signature: " + cell.toString());
          }
          header.add(cell.data as Signature);
        }
      } else {
        Data raw = rawRows[i];
        if (raw.datatype != DataType.list) {
          throw new Exception("Invalid data: " + raw.toString());
        }
        List<Data> row = [];
        for (Data cell in raw.data as List<Data>) {
          row.add(cell);
        }
        rows.add(row);
      }
    }
    return (header, rows);
  }

  static (List<Signature>, List<List<Data>>) decodeTestRows() {
    return decodeRows(
      decodeData(
        """{"\\u0007":[{"\\u0007":[{"\\u0006":{"name":"Students.id","data":{"\\u0002":null},"attributes":{"key":true,"nullable":false,"unique":false,"autoincrement":true,"reference":null,"default":null}}},{"\\u0006":{"name":"Students.name","data":{"\\u0001":null},"attributes":{"key":false,"nullable":false,"unique":false,"autoincrement":false,"reference":null,"default":null}}},{"\\u0006":{"name":"Students.idSchool","data":{"\\u0002":null},"attributes":{"key":false,"nullable":false,"unique":false,"autoincrement":false,"reference":["Schools",1],"default":null}}},{"\\u0006":{"name":"Schools.id","data":{"\\u0002":null},"attributes":{"key":true,"nullable":false,"unique":false,"autoincrement":true,"reference":null,"default":null}}},{"\\u0006":{"name":"Schools.name","data":{"\\u0001":null},"attributes":{"key":false,"nullable":false,"unique":false,"autoincrement":false,"reference":null,"default":null}}},{"\\u0006":{"name":"StudentsParents.idStudent","data":{"\\u0002":null},"attributes":{"key":false,"nullable":false,"unique":false,"autoincrement":false,"reference":["Students",5],"default":null}}},{"\\u0006":{"name":"StudentsParents.idParent","data":{"\\u0002":null},"attributes":{"key":false,"nullable":false,"unique":false,"autoincrement":false,"reference":["Parents",3],"default":null}}},{"\\u0006":{"name":"Parents.id","data":{"\\u0002":null},"attributes":{"key":true,"nullable":false,"unique":false,"autoincrement":true,"reference":null,"default":null}}},{"\\u0006":{"name":"Parents.name","data":{"\\u0001":null},"attributes":{"key":false,"nullable":false,"unique":false,"autoincrement":false,"reference":null,"default":null}}}]},{"\\u0007":[{"\\u0002":1501},{"\\u0001":"Tiwa"},{"\\u0002":4746},{"\\u0002":4746},{"\\u0001":"Luhiku Wahi"},{"\\u0002":1501},{"\\u0002":31356},{"\\u0002":31356},{"\\u0001":"Muhu Lehahiluti Wa"}]},{"\\u0007":[{"\\u0002":18158},{"\\u0001":"Ka Nome Ne "},{"\\u0002":396},{"\\u0002":396},{"\\u0001":"Nu Lomihiku "},{"\\u0002":18158},{"\\u0002":93131},{"\\u0002":93131},{"\\u0001":"Kewi "}]},{"\\u0007":[{"\\u0002":20264},{"\\u0001":"La Lako Ho"},{"\\u0002":4746},{"\\u0002":4746},{"\\u0001":"Luhiku Wahi"},{"\\u0002":20264},{"\\u0002":73926},{"\\u0002":73926},{"\\u0001":"Holo"}]},{"\\u0007":[{"\\u0002":20540},{"\\u0001":"Katohimini"},{"\\u0002":234},{"\\u0002":234},{"\\u0001":"Lotilihiku"},{"\\u0002":20540},{"\\u0002":54643},{"\\u0002":54643},{"\\u0001":"Nuho Liki "}]},{"\\u0007":[{"\\u0002":61457},{"\\u0001":"Tuniwako "},{"\\u0002":4558},{"\\u0002":4558},{"\\u0001":"Nukuhikumetini"},{"\\u0002":61457},{"\\u0002":14885},{"\\u0002":14885},{"\\u0001":"Hahu"}]},{"\\u0007":[{"\\u0002":62481},{"\\u0001":"Tuwa Mo"},{"\\u0002":437},{"\\u0002":437},{"\\u0001":"Wowila Wohikuka"},{"\\u0002":62481},{"\\u0002":62023},{"\\u0002":62023},{"\\u0001":"Hohukeha"}]},{"\\u0007":[{"\\u0002":69034},{"\\u0001":"Halalawowila "},{"\\u0002":4868},{"\\u0002":4868},{"\\u0001":"Ki Kihiku Wale Ma"},{"\\u0002":69034},{"\\u0002":16221},{"\\u0002":16221},{"\\u0001":"Kata"}]},{"\\u0007":[{"\\u0002":88481},{"\\u0001":"Honula La "},{"\\u0002":4710},{"\\u0002":4710},{"\\u0001":"Wahiku Ha Ka "},{"\\u0002":88481},{"\\u0002":23609},{"\\u0002":23609},{"\\u0001":"Kato"}]},{"\\u0007":[{"\\u0002":89886},{"\\u0001":"Nalu Ni"},{"\\u0002":631},{"\\u0002":631},{"\\u0001":"Nimehikuti "},{"\\u0002":89886},{"\\u0002":19103},{"\\u0002":19103},{"\\u0001":"Mama"}]},{"\\u0007":[{"\\u0002":95445},{"\\u0001":"Lehi"},{"\\u0002":234},{"\\u0002":234},{"\\u0001":"Lotilihiku"},{"\\u0002":95445},{"\\u0002":19839},{"\\u0002":19839},{"\\u0001":"Likanilaho"}]}]}""",
      ),
    );
  }
}
