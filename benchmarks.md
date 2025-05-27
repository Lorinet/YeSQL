## join idomeres

## use_database "students"
select ("Students", ("id", "name")) >>= join ("Schools", (("name", "id") -> (id == Students.idSchool && id < 5000 && (name >>= match "uk")))) >>= join ("StudentsParents", ("idParent") -> (idStudent == Students.id)) >>= join ("Parents", ("name" -> id == StudentsParents.idParent)) >>= collect
go

### 1.1s - extra kondiciokkal + regex matchhel

## use_database "students"
select ("Students", ("id", "name")) >>= join ("Schools", (("name") -> (id == Students.idSchool))) >>= join ("StudentsParents", ("idParent") -> (idStudent == Students.id)) >>= join ("Parents", ("name" -> id == StudentsParents.idParent)) >>= collect
go
### 2.3s - 100000x100000x100000x100000 equality-join

## use_database "students"
select ("Students", ("id", "name")) >>= join ("Schools", (("name") -> (id == Students.idSchool))) >>= collect
go
### <1s, konkretan instant - 100000x100000 equality-join

