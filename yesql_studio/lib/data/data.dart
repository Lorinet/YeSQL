import 'package:equatable/equatable.dart';
import 'package:json_annotation/json_annotation.dart';

import 'attributes.dart';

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
  none,
}

DataType dataTypeFromString(String key) {
  switch (key[0]) {
    case "\u0001":
      return DataType.string;
    case "\u0002":
      return DataType.integer;
    case "\u0003":
      return DataType.float;
    case "\u0004":
      return DataType.logical;
    case "\u0005":
      return DataType.dateTime;
    case "\u0006":
      return DataType.signature;
    case "\u0007":
      return DataType.list;
    case "\u0008":
      return DataType.map;
    case "\u0009":
      return DataType.procedure;
    default:
      throw new Exception("Invalid data type: $key");
  }
}

class Signature extends Equatable {
  final String name;
  final DataType dataType;
  final Object? defaultValue;
  final Attributes attributes;

  const Signature({
    required this.name,
    required this.dataType,
    required this.defaultValue,
    required this.attributes,
  });

  @override
  List<Object> get props => [name, dataType];
}

@JsonSerializable()
class Data extends Equatable {
  final DataType datatype;
  final Object data;

  Data({required this.datatype, required this.data});

  factory Data.fromJson(Map<String, dynamic> json) {
    String key = json.keys.first;
    DataType datatype = dataTypeFromString(key);
    if(json[key] == null) {
      datatype = DataType.none;
    }
    Object data = json[key] ?? "<none>";
    switch (datatype) {
      case DataType.dateTime:
        data = DateTime.parse(data as String);
        break;
      case DataType.signature:
        Map<String, dynamic> sigObj = data as Map<String, dynamic>;
        Map<String, dynamic> sigDataObj = sigObj["data"];
        Map<String, dynamic> sigAttrObj = sigObj["attributes"];
        Attributes attribs = Attributes.fromJson(sigAttrObj);
        String sigTypeKey = sigDataObj.keys.first;
        data = Signature(
          name: sigObj["name"],
          dataType: dataTypeFromString(sigTypeKey),
          defaultValue: sigDataObj.values.first,
          attributes: attribs,
        );
        break;
      case DataType.list:
        List<Data> list = [];
        for (Map<String, dynamic> sub in data as List<dynamic>) {
          list.add(Data.fromJson(sub));
        }
        data = list;
        break;
      default:
        break;
    }
    return Data(datatype: datatype, data: data);
  }

  Map<String, dynamic> toJson() => _$DataToJson(this);

  @override
  List<Object?> get props => [datatype, data];
}
