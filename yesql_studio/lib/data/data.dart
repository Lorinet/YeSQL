import 'package:equatable/equatable.dart';
import 'package:json_annotation/json_annotation.dart';

part 'data.g.dart';

enum DataType {
  integer,
  string,
  logical,
  float,
  dateTime,
  list,
  map,
  procedure,
  signature,
}

@JsonSerializable()
class Data extends Equatable {
  final DataType datatype;
  final Object data;

  Data({required this.datatype, required this.data});

  factory Data.fromJson(Map<String, dynamic> json) {
    DataType? datatype;
    var key = json.keys.first;
    Object data = json[key];
    switch (key[0]) {
      case "\u0001":
        datatype = DataType.string;
        break;
      case "\u0002":
        datatype = DataType.integer;
        break;
      case "\u0003":
        datatype = DataType.float;
        break;
      case "\u0004":
        datatype = DataType.logical;
        break;
      case "\u0005":
        datatype = DataType.dateTime;
        data = DateTime.parse(data as String);
        break;
      case "\u0006":
        datatype = DataType.signature;
        break;
      case "\u0007":
        datatype = DataType.list;
        List<Data> list = [];
        for (Map<String, dynamic> sub in data as List<dynamic>) {
          list.add(Data.fromJson(sub as Map<String, dynamic>));
        }
        data = list;
        break;
      case "\u0008":
        datatype = DataType.map;
        break;
      case "\u0009":
        datatype = DataType.procedure;
        break;
    }
    return Data(datatype: datatype!, data: data);
  }

  Map<String, dynamic> toJson() => _$DataToJson(this);

  @override
  List<Object?> get props => [datatype, data];
}
